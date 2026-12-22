"""The constants of crates/mercs-maths/src/single/constants.rs.

    python tools/maths/coefficients.py > crates/mercs-maths/src/single/constants.rs

Needs mpmath. Each polynomial is fitted at Chebyshev nodes with 300 bits and
its error measured with the coefficients rounded to f64.
"""
from mpmath import acos, asin, atan, cos, floor, log, lu_solve, matrix, mp, mpf, pi, sin, sqrt  # noqa: F401
import struct

mp.prec = 300


def bits(value):
    word = "%016x" % struct.unpack("<Q", struct.pack("<d", float(value)))[0]
    return "f64::from_bits(0x%s)" % "_".join(word[i : i + 4] for i in range(0, 16, 4))


def fit(g, top, terms):
    nodes = [top / 2 + top / 2 * cos(pi * (2 * k + 1) / (2 * terms)) for k in range(terms)]
    a, y = matrix(terms, terms), matrix(terms, 1)
    for i, z in enumerate(nodes):
        y[i] = g(z)
        for j in range(terms):
            a[i, j] = z**j
    return [float(c) for c in lu_solve(a, y)]


def show(doc, name, coefficients, error):
    print("/// %s Largest relative error 2^%.1f." % (doc, float(log(error, 2))))
    print("pub const %s: [f64; %d] = [" % (name, len(coefficients)))
    for c in coefficients:
        print("    %s," % bits(c))
    print("];")


def polynomial(c, z):
    return sum(mpf(k) * z**j for j, k in enumerate(c))


def odd(doc, name, f, limit, terms, sign):
    """f(x) = x + x^3 p(x^2)"""
    g = lambda z: (f(sqrt(z)) / sqrt(z) - 1) / z if z > mpf(10) ** -20 else sign
    c = fit(g, limit**2, terms)
    xs = [limit * k / 2000 for k in range(1, 2001)]
    show(doc, name, c, max(abs((x + x**3 * polynomial(c, x * x)) / f(x) - 1) for x in xs))


def even(doc, name, limit, terms):
    """cos(x) = 1 - x^2/2 + x^4 p(x^2)"""
    g = lambda z: (cos(sqrt(z)) - 1 + z / 2) / z**2 if z > mpf(10) ** -15 else mpf(1) / 24
    c = fit(g, limit**2, terms)
    xs = [limit * k / 2000 for k in range(1, 2001)]
    show(doc, name, c, max(abs((1 - x * x / 2 + x**4 * polynomial(c, x * x)) / cos(x) - 1) for x in xs))


print("//! Made by `tools/maths/coefficients.py`; do not edit.\n")
eighth = pi / 4 * (1 + mpf(2) ** -20)
odd("sin x = x + x^3 p(x^2), to an eighth of a turn.", "S", sin, eighth, 6, mpf(-1) / 6)
even("cos x = 1 - x^2 / 2 + x^4 p(x^2), to an eighth of a turn.", "C", eighth, 6)
odd("atan x = x + x^3 p(x^2), to an eighth.", "AT", atan, mpf(1) / 8 * sqrt(mpf("1.01")), 6, mpf(-1) / 3)
odd("asin x = x + x^3 p(x^2), to a half.", "AS", asin, mpf(1) / 2, 13, mpf(1) / 6)
print("/// The angles whose tangents are 1/4, 1/2 and 13/16, each with what `f64` leaves over.")
print("pub const ACROSS: [(f64, f64); 3] = [")
for tangent in (mpf(1) / 4, mpf(1) / 2, mpf(13) / 16):
    a = atan(tangent)
    print("    (%s, %s)," % (bits(a), bits(a - mpf(float(a)))))
print("];")
mp.prec = 1600
n = int(floor(2 / pi * mpf(2) ** (64 * 20)))
print("/// Sixty-four noughts, then the bits of 2/pi.")
print("pub const TWO_OVER_PI: [u64; 21] = [")
for w in [0] + [(n >> (64 * (19 - i))) & (2**64 - 1) for i in range(20)]:
    word = "%016x" % w
    print("    0x%s," % "_".join(word[i : i + 4] for i in range(0, 16, 4)))
print("];")
