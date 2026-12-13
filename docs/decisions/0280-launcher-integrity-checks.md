# 0280 · Launcher integrity and compatibility checks

The desktop launcher uses `ring` to hash imported media and authenticate the opt-in offline catalogue fixture. It uses `semver` to interpret engine and dependency version requirements. Both dependencies belong to the launcher alone for these checks. The architecture test still checks each crate’s complete direct dependency set.

Local folder and ZIP installation remains independent. The fixture has no network transport or default trust key.
