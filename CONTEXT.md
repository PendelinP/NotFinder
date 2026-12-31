# NotFinder

The vocabulary NotFinder uses for what the user sees and does. Behavioural
detail lives in `docs/specs/`.

## Language

### Notifications

**Toast**:
A floating card in the bottom-right corner of the front main window that tells the user about something. It is the app's only notification surface.
_Avoid_: banner, notification bar, notice banner

**Notice toast**:
A **Toast** carrying a short confirmation or progress message (for example "Path copied" or "Ejecting “USB”…"). It is either timed or sticky.
_Avoid_: notice banner, flash message

**Timed notice**:
A **Notice toast** that hides itself after a fixed time.

**Sticky notice**:
A **Notice toast** that stays until another notice replaces it or its owner takes it down. Used for progress such as ejecting, syncing or running a script. Closing it hides its progress until the owner's next notice. Its progress never cuts another notice short; it waits until that notice is gone.

**Error toast**:
A **Toast** reporting that something failed. It stays until the user dismisses it.
_Avoid_: error banner

**Update toast**:
A **Toast** offering a newer NotFinder release, showing that it is downloading, or reporting that the update failed. It carries action buttons.
_Avoid_: update banner

## Relationships

- A **Toast** is exactly one of **Notice toast**, **Error toast** or **Update toast**.
- A **Notice toast** is either a **Timed notice** or a **Sticky notice**.
