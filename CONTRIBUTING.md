# Contributing to BLOXFORGE

Contributions are welcome. Start with a reproducible issue, discuss significant changes before implementation, and keep pull requests focused.

## Development
1. Fork the repository and create a feature branch.
2. Build with cargo build --locked. On Termux, see the linker workaround in the README.
3. Run the offline smoke workflow locally where possible.
4. Add regression tests or a minimal reproduction for changed behavior.
5. Open a pull request describing the change, platform and test results.

For rendering changes, include real before/after previews. For Roblox compatibility, distinguish static validation, mock execution and actual Roblox playtests. Do not commit credentials, private places, generated build directories or unauthorized assets.

Good starting areas: CLI argument validation, GLB fixture coverage, documentation, UI layout, and platform portability.

By submitting a contribution, you agree that it may be distributed under the repository's MIT license.
