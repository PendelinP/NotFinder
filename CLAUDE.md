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
