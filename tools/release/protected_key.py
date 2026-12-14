"""Local Windows CurrentUser protection for an Ed25519 update key.

Operate on a trusted signing host. Only the separate .pub file is a build
input. Never point a hosted job or an untrusted checkout at the private key.
"""
import argparse
import ctypes as c
from ctypes import wintypes as w
from getpass import getpass
import hashlib
import os
from pathlib import Path
import sys

from cryptography.hazmat.primitives import serialization as ser
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

LABEL = b'OpenMercs Ed25519 update key v1\x00'


class Blob(c.Structure):
    _fields_ = [('size', w.DWORD), ('data', c.c_void_p)]


def _dpapi(value, protect):
    if os.name != 'nt':
        raise OSError('DPAPI requires the Windows account that created this key')
    crypt = c.WinDLL('Crypt32.dll', use_last_error=True)
    free = c.WinDLL('Kernel32.dll').LocalFree
    free.argtypes = [c.c_void_p]
    free.restype = c.c_void_p
    func = crypt.CryptProtectData if protect else crypt.CryptUnprotectData
    ptr = c.POINTER(Blob)
    func.argtypes = [ptr, c.c_void_p, ptr, c.c_void_p, c.c_void_p, w.DWORD, ptr]
    func.restype = w.BOOL
    buf = c.create_string_buffer(value, len(value))
    src = Blob(len(value), c.addressof(buf))
    dst = Blob()
    try:
        # CRYPTPROTECT_UI_FORBIDDEN, never CRYPTPROTECT_LOCAL_MACHINE.
        if not func(c.byref(src), None, None, None, None, 1, c.byref(dst)):
            raise OSError('Cannot open or protect this key in the current profile')
        return c.string_at(dst.data, dst.size)
    finally:
        c.memset(src.data, 0, src.size)
        if dst.data:
            c.memset(dst.data, 0, dst.size)
            free(dst.data)


def public(key):
    return key.public_key().public_bytes(ser.Encoding.Raw, ser.PublicFormat.Raw)


def check_path(p):
    if p.suffix != '.dpapi' or not p.is_absolute() or '..' in p.parts:
        raise ValueError('Use an absolute .dpapi path outside version control')
    for d in p.parents:
        if ((d/'.git').exists() or d.is_symlink()
                or getattr(d.lstat(), 'st_file_attributes', 0) & 1024):
            raise ValueError('Repository or redirected key path')
    for f in (p, p.with_suffix('.pub')):
        if f.is_symlink() or (f.exists() and
                              (not f.is_file() or f.stat().st_nlink != 1
                               or getattr(f.lstat(), 'st_file_attributes', 0) & 1024)):
            raise ValueError('Expected a private, regular key file')


def load(p):
    check_path(p)
    raw = _dpapi(p.read_bytes(), False)
    if not raw.startswith(LABEL) or len(raw) != len(LABEL) + 32:
        raise ValueError('Incorrect key format')
    key = Ed25519PrivateKey.from_private_bytes(raw[len(LABEL):])
    if p.with_suffix('.pub').read_text(encoding='ascii').strip() != public(key).hex():
        raise ValueError('Public key mismatch')
    return key


def create(p):
    check_path(p)
    if p.exists() or p.with_suffix('.pub').exists():
        raise FileExistsError('Refusing to replace an existing identity')
    key = Ed25519PrivateKey.generate()
    sealed = _dpapi(LABEL + key.private_bytes_raw(), True)
    if _dpapi(sealed, False) != LABEL + key.private_bytes_raw():
        raise ValueError('Protection check failed')
    with p.open('xb') as stream:
        stream.write(sealed)
    with p.with_suffix('.pub').open('x', encoding='ascii') as stream:
        stream.write(public(key).hex() + '\n')
    if public(load(p)) != public(key):
        raise ValueError('Key pair mismatch')


def backup(p, destination):
    if not sys.stdin.isatty():
        raise ValueError('Use an interactive terminal for encrypted backup')
    if not destination.is_absolute() or destination.suffix != '.pem':
        raise ValueError('Use an absolute encrypted .pem destination')
    check_path(destination.with_suffix('.dpapi'))
    secret = getpass('New backup passphrase (at least 20 characters) ')
    if len(secret) < 20 or secret != getpass('Confirm passphrase '):
        raise ValueError('Passphrases must match and be at least 20 characters')
    key = load(p)
    data = key.private_bytes(ser.Encoding.PEM, ser.PrivateFormat.PKCS8,
                             ser.BestAvailableEncryption(secret.encode()))
    if public(ser.load_pem_private_key(data, secret.encode())) != public(key):
        raise ValueError('Encrypted backup round trip failed')
    with destination.open('xb') as stream:
        stream.write(data)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=['create', 'verify', 'backup'])
    parser.add_argument('path', type=Path)
    parser.add_argument('--destination', type=Path)
    args = parser.parse_args()
    if args.action == 'create':
        create(args.path)
    if args.action == 'backup':
        if args.destination is None:
            parser.error('backup needs --destination')
        backup(args.path, args.destination)
    key_id = hashlib.sha256(public(load(args.path))).hexdigest()[:16]
    print('Protected update key verified. Public key ID', key_id)
