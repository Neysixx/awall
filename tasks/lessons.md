# Lessons

- Run every development build with an isolated `HOME`, even for `--help`. A migration placed at startup renamed the user's real folders. Migrations belong in `awall install`.
- Test an update from the published version with a changed binary and other extensions loaded after awall. Reinstalling the same binary hides restart bugs.
