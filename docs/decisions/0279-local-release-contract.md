# 0279 · Rehearse versioned installations against an authenticated package inventory

12 December 2026 · Private review

## Decision

Use an independent release number for the product. The review line starts at 1.0.0-rc.0 and advances to 1.0.0-rc.1. Release tags prefix the complete version with v. The current Windows target is windows-x64 (MSVC). macos-arm64 uses Metal on Apple Silicon. android-arm64 uses the separately locked arm64-v8a crate. SteamVR uses the Windows installation and its OpenXR entry. Linux has build and test coverage. No Intel Mac release has been qualified.

The compatibility fields are distinct. Record the full Git revision in the signed manifest and set MERCS_BUILD_ID to the first ten digits of that exact clean SHA when building. A matching set of binaries with the wrong stamp fails the release check. A warmed target once retained a watched HEAD path from a different detached worktree. Always inspect the IDs read from the binaries before assembling a package. The internal openmercs 0.1.0 network product string stays compatible with the existing parser. Match protocol 28 adds gameplay content checks and recipient capability. The HTTP master API stays at 1. RULE 140 selects Classic's original cadence and preserves the RULE 139 decoder. The SDK and release manifest each start at schema 1.

## Ownership

The player supplies the original files and any personal music. The game owns its existing install, graphics, sound, controls, careers and identity formats. The launcher delegates validation to the same game code through a bounded, local child operation. Machine choices without a game setting live in launcher.json. Shell defaults affect a new company. A loaded career retains its own rules and presentation. Explicit overrides are reported separately. A launcher profile lease and game and server leases guard supported writers. Always copy user data to separate storage before moving to a release that changes its format.

Build package inputs only from tracked runtime paths and allowlisted binaries. Additional content needs a reviewed digest and permission to distribute. Keep development paths, personal data, source designs, reports, game archives, owner recordings, configuration, private keys, developer logs, caches and PDBs outside delivered data. Retain matching symbols privately. A local review build can still contain compiler paths and embedded development fallback paths. It cannot pass a public privacy gate without a separate inspection.

## Updates and rollback

The signed manifest describes the exact concatenated file stream. Each file and each independently downloaded part has a SHA-256 and byte count. Each part is below 2 GiB. Ed25519 authenticates the exact manifest bytes. The pinned trust set supports an overlap window during rotation. A build with no configured key cannot install a package. The local channel accepts only an explicit loopback fixture. Stable selects a published release. Preview selects a published release candidate. Configure the repository and trust roots at build time. An authenticated private feed needs separate credentials outside the program and has no fallback embedded token.

Desktop installation stages into a fresh slot. Check its signature, target, file bounds, hashes and minimum launcher before changing current.json. The installed bootstrap reads this atomic pointer. Replacing a slot also updates the game-side launcher and helper. Keep the previous healthy slot through startup, and require health before another update. Explicit rollback verifies the predecessor and retains the high water mark. A corrected package needs a higher version and sequence. Do not roll back a career by overwriting it with an older copy. An interrupted staging directory is inert until a validated switch. Repair uses the original signed version. Conditional resume and reclamation of obsolete slots need separate testing.

Use the OS package installer on Android. Both review APKs need the same application ID, key and an increasing versionCode. Refusing installation leaves the current application available. The review ID is com.openmercs.review.gl1. The signing identity is separate from production and from the historical phone build. On macOS the sealed application has to be replaced as a bundle, with platform verification before promotion. The native packaging rehearsal only produces an ad-hoc review image.

## Content handshake

Connection setup asks for the resolved gameplay set on the reliable channel before sending the interactive player's hello and claiming a seat. Package identity includes ordered, validated payload hashes. Compare it again at the authoritative match or co-op hello even if the peer bypasses preflight. No server content is fetched or executed. Classify unknown changes as gameplay. The only exempt case is an independent tint consumed solely by title artwork. A dependency on that package brings it into the gameplay set. Directory listings are discovery hints. A mismatch can return a supervised desktop launch to ADDONS. Preserve the existing sheet check at ready. An activated profile is immutable for the current process.

## Promotion

The release workflow is separate from ordinary CI. Manual runs are rehearsal only. Bind promotion to the reviewed SHA, the exact native asset hashes, a signed private test receipt and an approved environment. Test-key packages never satisfy the release gate. Public rights, issuer signatures, live service checks, real-device acceptance and hosted release testing remain separate owner decisions. See tools/master-server/deployment notes and tools/android/REVIEW.md.
