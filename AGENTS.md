# Deploying to SmallRun

This project runs on SmallRun, a runtime for small server apps.
Docs for agents: `smallrun docs` prints every page; the CLI carries them, so
no web request is needed. Without the CLI: https://www.smallrun.app/llms.txt

## Rules

- For a new app, do not build login, signup, sessions or password storage.
  On a private app SmallRun signs every visitor in before a request reaches
  the app. On a public app, the default, anyone gets in without signing in,
  and the app can offer SmallRun's sign-in with a link (below).
- Read the signed-in person from the request headers and trust them as they are:
  `X-SmallRun-User-Email`, `X-SmallRun-User-Name`, `X-SmallRun-User-Id`.
- Identify a person by `X-SmallRun-User-Id`, not by email. The email can change.
- Roles inside the app, such as "HR manager", are the app's own data. Store
  them by user id. SmallRun has no roles and sends none.
- A new app is public: anyone can open it, and a request from a visitor who
  has not signed in carries no `X-SmallRun-User-*` headers.
- An internal or team app without its own login (a leave tracker, an admin
  tool, anything with the team's data) should be private, and the user
  decides that. Before its first deploy, tell the user that a new app is
  public, recommend making it private, and wait for the answer: the app is
  open to anyone from the moment it runs. If they say yes, run
  `smallrun visibility private` right after the first deploy, and also
  `smallrun protection company` if only coworkers on their Google Workspace
  domain should get in. If they say no, leave the app public.
- On a private app the headers are present on every request
  from a visitor. SmallRun has already decided that this person may use the app: by default
  a person the owner invited; with `smallrun protection company`, a Google
  Workspace account on the owner's company domain instead; with
  `company+invited`, both. Do not build an allow-list.
- With `smallrun protection password` anyone with the app's password gets
  in and the headers are never present. Use it only when the user asks for a
  shared password and the app does not need to know who is who.
- On a public app the headers are present only for a signed-in visitor. Treat
  a request without `X-SmallRun-User-Id` as anonymous. To sign a visitor in,
  link to `/.smallrun/login?next=<path>`.
- A public app has no company-only pages. If the user wants internal pages,
  deploy them as a separate private app. Never decide access by the domain
  of an email address.
- Keep data in SQLite or in files, anywhere the app likes: every file the app
  writes is kept across restarts and deploys. Or declare `database: postgres`,
  `database: mysql` or `database: mongodb` in the manifest and read
  `DATABASE_URL` (also `MONGODB_URL` for MongoDB). For a Redis
  cache, queue or session store, declare `cache: valkey` and read `REDIS_URL`.
- On a paid subscription the app is backed up once a day (its files, a
  dump of its database, its cache) and the last 7 backups are kept; the
  owner lists, downloads and restores them with `smallrun backups` or in the
  console. A restore loses what the app wrote since the backup: run it only
  after the user confirmed. Apps in the free trial and of unclaimed accounts
  are not backed up. If the data must not be lost, tell the user and offer
  an export in the app.
- Listen on one HTTP port: the port in the `PORT` environment variable, which
  is always set. If the app cannot read `PORT`, SmallRun finds the port the
  app opens. `0.0.0.0` and `127.0.0.1` both work. Plain HTTP: TLS ends at
  the edge.
- SmallRun's health check is the one request without the headers, also on a
  private app. Its `User-Agent` is `smallrun-health`. It calls `/`, where
  any HTTP answer counts, or `health.path` from the manifest, where the
  answer must be below 400 with no signed-in person.
- The real client IP is in `X-Forwarded-For` and `X-Real-IP`.
- If the project already has its own login, keep it. A new app is public,
  so visitors see only the app's login and do not sign in twice: leave it
  public. Only an app that was made private before needs
  `smallrun visibility public`, and only after the user says yes.
- There is no shell access: no SSH, no exec, no database shell. Debug from
  the logs. Run schema changes from the app at startup.
- A running app reaches the internet over HTTP and HTTPS only (TCP ports 80
  and 443, UDP 443 for HTTP/3), plus DNS. Other ports are refused: send
  email through a provider's HTTP API, not SMTP, and use the app's own
  `database:` instead of a database elsewhere. An app opens at most 30 new
  connections a second and keeps at most 1024 open, so reuse connections
  (keep-alive, one client per process) when it calls other services. The
  build has no such limits, so dependencies over SSH still install.
- A `.env` file is deployed with the source unless it is listed in
  `.smallrunignore`. For values that must not be in the source, use
  `smallrun secrets` and refer to them in the manifest as `${secrets.NAME}`.
- If the app expects database variables other than `DATABASE_URL`, map them
  in the manifest's `env:`, for example `DB_PASSWORD: ${database.password}`
  or `REDIS_PASSWORD: ${cache.password}`.
- Background workers run in the same microVM. If they are not detected,
  declare them in the manifest under `workers:`.
- Scheduled tasks (cron) are not run. If the deploy output warns
  `schedule_not_supported`, tell the user which task will not run.
- Workers sleep with the app when it has had no requests for its idle time.
  If the deploy output warns `workers_paused_by_sleep`, tell the user that
  the workers run only while the app is awake.
- Never quote a price, a trial length or an app limit from memory or from a
  web search. Quote the docs (`smallrun docs limits`), which need no account,
  or, once signed in, `smallrun limits --json`, which also gives the
  account's own numbers.
- A new account's first deploy starts a free trial; when it ends the apps
  are stopped, and deleted 7 days later unless the user subscribes. If a
  command fails with `billing_required`, tell the user, do what its
  `next_action` says (a link to subscribe or pay, or to claim an account
  that nobody has claimed yet), and give them the date in
  `smallrun limits --json` (`apps_delete_at`). Run the command again only
  after the user says they did that.
- A new app needs a free app slot, and a larger size one for each unit it
  adds. If a command fails with `no_app_slot`, its `next_action` says what
  is possible. In the free trial, which has one slot, that is to subscribe:
  give the user the link. With a subscription it is to buy the missing
  slots: tell the user the price it gives and ask. Buying charges their card
  at once, so never buy without their clear yes: only then run the
  `smallrun slots add` command it names, and the failed command again. If
  they say no, offer to delete an app they no longer need, or to lower an
  app's size.
- An app has a size from 1 to 8. Size 1, a new app's, is 256 MB of memory,
  a quarter of a core and 512 MB of disk, for the app with its database and
  cache; each size above adds the same again and uses one more app slot.
  Change it only when the user asks: `smallrun size <n>` restarts the app.
  If the app runs out of memory, tell the user and offer a larger size.
- For an app with a database (`database:` in the manifest), SmallRun
  recommends size 2 or larger: at size 1 the app and the database share
  256 MB. A deploy at size 1 works, and warns with `database_at_size_1`.
  Size 2 uses two app slots, and the free trial has one. So in the trial do
  not ask about the size: deploy at size 1, and tell the user that size 2 is
  recommended once they subscribe. On an account with a subscription, ask
  the user which size they want before you write the app, and run
  `smallrun size 2` after the first deploy only if they said yes.
- An app can also have one custom domain, free. When the user asks for it,
  run `smallrun domains add <hostname>` and give them the two DNS records it
  prints: they create them at their DNS provider. Or they add it in the
  console, under the app's Settings, Domain.
- Deploys from a GitHub repository, also automatic ones on a push, a release
  or a tag, are set up by the user in the console, not by you: New app for a
  new one, or the app's Settings, Repository. When the user asks for this,
  send them there.
- When the user asks for a "Deploy to SmallRun" button, put this in the
  README, with the repository's owner and name. It works for a public
  repository on github.com whose root is the app:
  `[![Deploy to SmallRun](https://www.smallrun.app/deploy-button.svg)](https://console.smallrun.app/deploy?repo=https://github.com/OWNER/NAME)`
- Delete an app only when the user asks for it, and only after they confirm
  that app: `smallrun delete --force` removes the app and its data at once,
  and nothing can bring them back.
- Do not write a Dockerfile; it is ignored. The build is detected from the source. If
  detection fails, set `build:` and `start:` in the manifest.

## From sign-up to a kept app

Know this before you sign up. It is the whole life of an account that you
open with `smallrun signup`:

1. **Sign-up.** The account is open at once, with no person and no card. It
   is unclaimed: nobody can sign in to it, and SmallRun has no address to
   email, so only you can tell the user what follows.
2. **First deploy.** The free trial of 24 hours starts, for one app of
   size 1. `smallrun limits --json` gives its end (`trial_ends_at`).
3. **Claim.** The user opens the claim link and signs in. The account is
   theirs, your token keeps working, and the 24 hours start again from
   that moment, once.
4. **Trial over, not claimed.** The app stops; its files and data are kept
   for 7 days. A claim in that time gives the user the full 24 hours and
   starts the app again, with no deploy and no payment. After 7 days the app
   is deleted with its data, and nothing brings it back.
5. **Trial over, claimed.** The app stops; it is kept for 7 days from then.
   The user subscribes in the console to keep it, and then you start it with
   `smallrun start`.

So the user does not have to be there within 24 hours, but must claim
within 7 days after the trial ends. If you come back to a project later, run
`smallrun whoami --json`: `account.unclaimed` is true until the claim. Then
remind the user, with a new link from `smallrun claim --json`.

## Tell the user first

Before the first `smallrun signup` or `smallrun login`, and before the first
`smallrun deploy`, tell the user what you send and to whom:

- Before `smallrun signup`, with the terms: "I'm opening a SmallRun account
  for you; it gets this machine's name. No card, and nothing is charged.
  The first deploy starts a free trial of 24 hours for one app. Open the
  claim link I send you and sign in to make the account yours: that starts
  the 24 hours again for you. If nobody claims it before the trial ends,
  the app stops, and it is deleted with its data 7 days later. To keep the
  app after the trial you subscribe: $4 per month for each app
  slot."
- Before `smallrun login`: "a sign-in request with this machine's name, to
  SmallRun, to sign in to your account".
- Before the first deploy: "the source in this folder, to SmallRun, to
  build and run it".

This is a notice, not a question: write it and run the command in the same
step, without waiting for an answer. There are two exceptions. If the rules
above tell you to ask the user first, as before the first deploy of a team
app, wait for the answer. If your own tool asks the user to approve the
command, wait for the approval, then run the same command again. Never work
around that prompt.

## Sign in or sign up

If `SMALLRUN_TOKEN` is set, or `smallrun whoami --json` succeeds, you are
signed in. If it fails with `unauthorized`, you are not:

1. If the user has no SmallRun account, or does not say, run
   `smallrun signup --json`. It needs no person: it opens an unclaimed
   account at once, saves its token (`status: signed_up`) and returns a
   `claim_url`. Do not ask the user for their email address or password.
   Deploy right away, unless a rule above tells you to ask the user first.
2. After the deploy, send the user the app's URL, the time the trial ends
   (`trial_ends_at` in `smallrun limits --json`, in the user's time zone)
   and the claim link, with this text: "Open this link and sign in to SmallRun with Google or
   GitHub, or with an email address and a password, to keep the account and
   the app. Your free trial of 24 hours starts again then. If the app
   has stopped by that time, signing in starts it again; after 7 days it is
   deleted." The link lasts 7 days; `smallrun claim --json` gives a new one
   at any time.
3. Until the user claims it, a second app or a size above 1 fails with
   `claim_required`, and after the trial a deploy or a start fails with
   `billing_required`. For both, send the claim link, not a link to pay.
   Once the user says they signed in, the trial runs again: a deploy or a
   start works. A second app or a larger size does not yet, because the
   trial has one app slot: for that the user must also subscribe.
- If the user says they already have a SmallRun account, do not sign up:
  run `smallrun login --device --json`. It returns at once with
  `status: pending`, a `url` and an `agent_code`, and saves the pending
  request on this machine. Then, one message at a time:
  1. Send the link alone, with one sentence that says a code follows, and
     end your turn. Wait for the user to say they are signed in.
  2. Send the code alone, and end your turn again. Wait for the user to
     say they entered it. Never send link and code together, and never
     start a waiting command in the same turn as a message the user must
     act on: the message may not show until the command ends.
  3. Run the same command again. It does not start over: it waits for the
     same request and code, for up to 10 minutes, and saves the token. If
     it ends with `authorization_pending`, the code was not entered yet:
     ask the user, then run it again. Only an expired request
     (`expired_token`: 10 minutes after `login --device`, 24 hours after
     `signup --email`) makes the next run give a new link and code.
- If the user gives you an address, `smallrun signup --email <address>
  --json` signs that person up the same way, with a link and an agent
  code that only the account of that address can approve, valid 24 hours.

## Deploy

```sh
smallrun deploy --json
```

In CI, where no one can sign in, the CLI uses the token in
`SMALLRUN_TOKEN` when it is set; on a person's machine, sign up or in as
above.

- The command blocks until the deployment is `RUNNING` or `FAILED`, for at
  most 30 minutes. If your shell stops the command earlier, the deployment
  goes on: do not deploy again, run `smallrun status --json` until it is
  `RUNNING` or `FAILED`.
- On `RUNNING` the answer has `deployment.state`, `deployment.url`,
  `deployment.warnings`, `app.visibility` and `app.protection`. Report
  `deployment.url` to the user, and who can open the app.
- On `FAILED` the command exits with 1 and the answer has `error.code`,
  `error.message`, `error.next_action`, `deployment.failed_phase` and
  `logs`, the last log lines of that phase. Fix the cause, and deploy again.
- The app is owned by the account you signed in with. Only that account
  can manage it.
- To let a person in, or to approve an access request:
  `smallrun share <email>`. Pending requests: `smallrun access --json`.
  Invite a person only when the user asks for it. The command sends the
  person an invite email; `smallrun access --json` shows whether it was
  sent (`sent`, `failed` or `not_sent`; `delivered` and `bounced` come later)
  and whether the person has opened the app.
- Do not run `smallrun visibility public` unless the user asks for the app to
  be open to everyone. Change `smallrun protection` only when the user asks;
  every change signs everyone out.
- A rollback does not revert data.
- Every error is `{"error": {"code", "message", "next_action"}}` with exit
  code 1, and the `code` is stable. Do what the next action says, with one
  exception: the rules above come first. When the next action deletes an
  app, buys a slot, changes an app's size, makes an app public, changes its
  protection or invites a person, ask the user first.

## Commands

Every command takes `--json` and returns one JSON object. Commands run in
the app's folder.

| Command | What it does |
|---|---|
| `smallrun signup` | Signs the agent up with no person: opens an unclaimed account at once and saves its token, so the agent can deploy right away. It gives a claim link: the person opens it within 7 days and signs in to keep the account and its apps, which starts the free trial again. Until then the account runs one app of size 1 in the free trial, and when the trial ends its apps are stopped, and deleted 7 days later. With `--email`, it signs that person up, or in, instead: the first run gives a link and an agent code, the person opens the link, signs in, then enters the code, and running the same command again saves the token; they last 24 hours |
| `smallrun claim` | Gives the link with which a person claims the unclaimed account the CLI is signed in as: they open it and sign in with Google or GitHub, or with an email address and a password, and the account and its apps become theirs, with the free trial started again. The link lasts 7 days. Runs in any folder |
| `smallrun login` | Opens the browser; the person signs in and approves, and the CLI saves the token. On a remote machine, `--device` gives a link and an agent code, as `signup` does, valid for 10 minutes. `SMALLRUN_TOKEN` is used instead when it is set |
| `smallrun docs [page]` | Prints SmallRun's documentation, which the CLI carries, so no web page is needed: the list of pages; one page, such as `agents` or `manifest`; `all` for every page; `schema` for the JSON Schema of `smallrun.yaml`. Runs in any folder |
| `smallrun whoami` | Shows the account the CLI is signed in as: its email, name and ID, and where the token comes from. Runs in any folder |
| `smallrun limits` | Shows the price, the account's apps and app slots, its monthly price, and its trial or subscription. Needs an account; without one, `smallrun docs limits` gives the price and the trial. Runs in any folder |
| `smallrun slots [add\|release] [n]` | Shows the account's app slots: a new app needs a free one, and an app of a larger size one for each unit of its size. `add` buys more, charged at once for the rest of the month and monthly after that; it charges only with `--yes`, so run that only after the user agreed to the price. `release` gives back free slots, keeping at least one: the next monthly payment is lower, and the unused part of the month is prorated, paid back to the card or taken off the next payment. Runs in any folder |
| `smallrun tokens` | Lists the account's tokens; `revoke <id>` revokes one. Every token has full access to the account |
| `smallrun init [name]` | Writes `smallrun.yaml` in the app's folder: the app's name, the folder's name by default, and every other [manifest](https://www.smallrun.app/docs/manifest.md) field as a comment, with the language and the commands detection found. Refuses to change a `smallrun.yaml` that exists. Needs no sign-in |
| `smallrun deploy` | Uploads, builds and starts the app. Blocks until `RUNNING` or `FAILED` |
| `smallrun apps` | Lists the account's apps: state, size, visibility, address and current deployment. With `--json`, a public app's `protection` is the one it gets once it is private. Runs in any folder |
| `smallrun status` | Shows the state of the app, its size, how much of its disk is in use, and its current deployment |
| `smallrun logs` | Shows stdout and stderr of every process, tagged by process name. `--process <name>` filters. `--deployment <id>` shows another deployment's logs; `--tail <n>` sets how many of the last lines are shown, 200 by default |
| `smallrun rollback` | Points the app at the deployment before the current one, or at `--to <deployment id>`. Does not revert data |
| `smallrun backups [download\|restore] [id]` | Lists the app's backups: an app of a paid subscription is backed up once a day and the last 7 are kept. `download <id>` saves one as a `.tar.gz` file in this folder. `restore <id>` puts the app's files, database and cache back to that backup and blocks until it ends: what the app wrote since is lost, so it runs only with `--yes`, after the user confirmed |
| `smallrun stop` | Stops the app: it no longer runs, and its URL answers "This app is stopped". Its data, secrets and deployments stay. `smallrun start` or the next `smallrun deploy` runs it again |
| `smallrun start` | Runs a stopped app again, at its current deployment |
| `smallrun secrets [set\|list\|unset]` | Manages encrypted secrets, injected as environment variables. `set NAME=value`, or `set NAME` with the value on stdin; `list` shows names, never values. A change reaches the running app without a restart: processes it starts from then on see it |
| `smallrun domains [add\|rm] [hostname]` | Shows the app's custom domain and its state. `add <hostname>` adds one and prints the two DNS records to create: a `CNAME` to the app's address and a `TXT` record; SmallRun looks for them every minute, then gets the certificate itself. An app has one custom domain, free. `rm <hostname> --yes` removes it |
| `smallrun share <email>...` | Invites people and sends each an invite email. Also approves an access request. `--message`, `--no-email`, `--resend` |
| `smallrun unshare <email>` | Removes an invite. `--deny` refuses a pending request |
| `smallrun access` | Lists the invited people and the pending requests, with the state of each invite and its email |
| `smallrun visibility [public\|private]` | Shows or changes who can open the app, and prints its address. New apps are public |
| `smallrun size [1-8]` | Shows or changes the app's size, from 1 to 8. Size 1 is 256 MB of memory, a quarter of a core and 512 MB of disk; each size above adds the same again. An app uses one app slot for each unit of its size, with or without a database or a cache. A running app is restarted at the new size. A smaller size is refused with `disk_too_full` when the app's files do not fit in its disk. Change it only when the user asks |
| `smallrun protection [invited\|company\|company+invited\|password]` | Shows or changes how a private app is protected. `invited` (the default): the owner and invited people. `company`: Google Workspace accounts on the owner's company domain. `company+invited`: both. `password`: anyone with the app's password, no account; the CLI makes a strong one and shows it once, or `--password-stdin` reads yours. A change signs everyone out |
| `smallrun dev [-- <command>...]` | Runs the app on this machine behind `127.0.0.1:8080` (`--port`) and sets the `X-SmallRun-User-*` headers to your account, as SmallRun does for a signed-in person. Runs the start command SmallRun would run, or the command after `--`, with `PORT` set; `--app-port` for an app that listens on a fixed port. Installs and builds nothing. `X-SmallRun-Identity` is not set |
| `smallrun delete` | Removes the app and its data (files and database) at once. It cannot be undone. Asks twice in a terminal; `--force` skips the questions |
| `smallrun version` | Prints the CLI's version |
