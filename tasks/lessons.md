# Lessons

- Run every development build with an isolated `HOME`, even for `--help`. A migration placed at startup renamed the user's real folders. Migrations belong in `awall install`.
- Test an update from the published version with a changed binary and other extensions loaded after awall. Reinstalling the same binary hides restart bugs.
- Look at the screenshots, not only at counters: a blur source had its image but a size of zero, and every counter was fine.
- Test extensions in the user's real load order. `gnome-extensions disable` stays in the settings of the isolated home: reset `disabled-extensions` before each run.
