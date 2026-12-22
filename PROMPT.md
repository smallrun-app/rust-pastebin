# How this app was made

An agent wrote this app from the prompt below: Claude Opus 5.6, in Claude Code, on 22 December 2026. Copy the prompt to your own agent, change what you like, and let it build and deploy your version.

## Prompt

```text
Build a pastebin in Rust, ready to deploy on SmallRun. First read https://www.smallrun.app/AGENTS.md and follow its rules.

- A signed-in person can paste a text of at most 256 KB, with a title if they want, and choose how long it is kept: a day, a week or a month. It gets an address with a long random id, such as /p/<id>.
- Anyone with the address can read the paste, with line numbers, and get the plain text at /p/<id>/raw. Nobody can list other people's pastes.
- A signed-in person sees their own pastes with the time each one ends, and can delete them. A person can have at most 50 pastes.
- A paste whose time is over is gone at once for readers, and its files are removed from the disk soon after.
- A visitor who has not signed in sees one page that says what the app does, with a sign-in link.
- Keep each paste in files, with no database. A crash in the middle of a write must not leave half a paste.
- Use a small web framework and few crates, none of which needs a C library. Render the pages on the server, with no JavaScript. Make it look clean on a phone and in dark mode.
- Protect the forms against cross-site requests, check every input, and never let a browser run what somebody pasted.
- Add a health check at /healthz and tests.
- Write a short README.md: what the app does, how to run it and its tests locally, and how to try it as a signed-in person with curl.

Keep the code small and easy to read. Run the tests before you finish. Do not deploy it.
```

## What was added to the prompt

The agent was also told to work in an empty folder, to write in English, to do no more than the prompt says, and to leave no build output behind. It was told to keep `Cargo.lock`, and to build outside the project.

Not written by the agent: this file, `LICENSE`, `AGENTS.md` (a copy of https://www.smallrun.app/AGENTS.md), and in `README.md` the button and the section "Deploy your own copy". The code is as the agent left it.
