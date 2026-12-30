# NotFinder

## Replies to issues and discussions

End replies on GitHub issues and discussions with a short PS that kindly asks
for a star, whenever it fits. For example, from the discussion about tags:

> PS: If NotFinder has earned a spot in your Dock, a ⭐ for the repo would be a
> lovely little thank-you. It also brings us a step closer to being officially
> listed in Homebrew. No strings attached, though: tags are on the list either
> way. 🙂

* **Write it fresh each time**, in this tone and in the language of the reply.
  Tie the last sentence to the topic of the thread, and only promise what is
  actually planned.
* **It fits** when the person likes NotFinder, suggests something, or gets good
  news, such as a feature or fix that is now released.
* **Leave it out** when the person is annoyed or lost data, when the answer is a
  no, or when the thread is about something sensitive, such as credits or
  licensing.
* **Ask once per thread.** Check the earlier replies first, and skip it if the
  person says they already left a star.

## Release notes

A release isn't done until its notes are. The workflow only writes the download
part and a list of pull requests. Once the release is published, add what
changed, so that people see it at a glance. Release 0.1.29 is the example.

* **"What's new" goes to the top**, above "Download", with the groups **New**,
  **Changed** and **Fixed**; leave out the empty ones. One point per change
  that people notice, the most important first.
* **Write for the people who use NotFinder:** what they can do now and where to
  find it, in plain English, not how it was built. Link the issue it came from.
* **Point out what works differently than before**, such as a shortcut or a
  default, so that nobody has to find out by accident.
* **Leave nothing out:** go through `git log vOLD..vNEW` and the merged pull
  requests. Mockups, blog posts and internal work stay out.
* **Keep the rest as the workflow wrote it.** Take the notes with
  `gh release view vX.Y.Z --json body --jq .body`, add the section, save them
  with `gh release edit vX.Y.Z --notes-file notes.md`, and look at the page
  once.

## Issues after a release

Everyone who opens an issue hears from us once their topic is in a release, so
that nobody is forgotten. When the release notes are done, go through the
issues and comment wherever that news is still missing. The last reply in #70
is the example.

* **Find them all:** look up the issue or discussion behind every change in
  `git log vOLD..vNEW` and the merged pull requests. Include closed issues:
  most are closed by the merge, before the release is out.
* **Check that it is really in:** `git tag --contains <commit>` must list the
  version. #64 was merged on the day of 0.1.29, but isn't part of it.
* **Say that it is released:** name the version, link the release, and say what
  they can do now and where to find it. If an earlier reply already explained
  it, a sentence or two is enough; "will be part of the next release" alone
  doesn't count as the news. Mention others in the thread who asked for it too.
* **If only a part is in,** say what is still missing and leave the issue open.
  Otherwise close it if it is still open.
* **Then look for people still waiting:** issues without any reply from us, or
  with a question after our last one. Don't promise anything there; list them
  for the maintainer.
* **Finish with a short overview** for the maintainer: where you commented, and
  which issues you left out and why.

## Mockups for feature ideas

When an idea changes the UI, show it as mockups before building it. Issue #34
(Drop Stack) is the example.

* **First for the maintainer:** a few variants with a recommendation, plus the
  workflow of the recommended one step by step. Point out where the idea
  clashes with the specs, `00-decisions.md` or existing shortcuts.
* **Then in the reply:** once a variant is chosen, put its mockups into the
  answer and say clearly that nothing is built yet.
* **They look like the real app:** start from the template in `docs/mockups/`
  (see its README) and render with `docs/mockups/shoot.sh <page>`. Keep the UI
  in English and use made-up files and folders, never real names or paths.
* **Attach the images yourself:** reference them in the text as
  `![Mockup: what it shows](./name.png)` and post with
  `gh issue comment <number> --body-file reply.md --attach ./name.png` (one
  `--attach` per image). `gh` uploads them and replaces the paths.

## A test for every bug we fix

Every bug fix comes with tests that would have caught the bug, so that it
doesn't come back.

* **The test first, then the fix:** write the test, run it and see it fail
  because of the bug. Then fix the bug until it passes. If the fix came first,
  take it out for a moment to see that the test fails without it.
* **Test what was reported:** the same steps and values as in the issue, plus
  similar cases that the same cause could break.
* **Bugs in the UI count too:** move the logic behind them into a function that
  can be tested without a window.
* **If a test isn't possible,** such as for real hardware or macOS itself, say
  so in the pull request, and what you checked by hand instead.

## One worktree per branch

Several branches are often in progress at once, so make changes in a git
worktree of their own, never in the main checkout.

* **New work:** a new branch and worktree from the latest `origin/main`, unless
  it builds on another branch.
* **Follow-up work:** use the worktree the branch already has
  (`git worktree list`).
* **Not needed** when no files in the repo change, such as for questions,
  reviews and replies to issues.
* **Running the app:** set `NOTFINDER_SUPPORT_DIR` to a folder of its own, so
  that builds of different branches don't share settings.
* **Commit what should last**, including mockup sources. Remove the worktree
  only after the branch is merged and nothing uncommitted is left.
