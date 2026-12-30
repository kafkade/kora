# Contract: screens and files

What each screen offers and says. Layout follows D1 A, D2 A and D9 A. System
components only.

## Places

| Place | iPhone | Mac |
| --- | --- | --- |
| Library | First tab: notice, search field, shows by title | Sidebar: Up Next, then shows; the notice at the bottom |
| Up Next | Second tab: notice, queue | First sidebar item |
| Show | Pushed from Library | Main area |
| Add a show | Sheet with address, preview and **Add** | Same |
| Import | System file picker, then a summary sheet | Same |
| Export | Choice about private feeds if any, then the system save dialog | Same |
| Search | Field at the top of Library | Toolbar field |

Until PR 4 the iPhone app has only the Library screen, without tabs or search.

## Actions

| Action | iPhone | Mac |
| --- | --- | --- |
| Add a show, import | **+** menu | **+** menu, File menu |
| Export, refresh all | **…** menu, pull to refresh | File menu, toolbar, ⌘R |
| Refresh or remove a show | Show's **…** menu | Toolbar, context menu |
| Play next, Add to end, Mark played or unplayed | Context menu and swipe | Context menu, Episode menu |
| Reorder Up Next | Drag; Move up and Move down actions | Drag; ⌥⌘↑ and ⌥⌘↓ |

Every action also has a VoiceOver action or a menu item. "Play next" only changes the
queue. No control plays audio.

## Wording

| Where | Text |
| --- | --- |
| Notice | "Nothing is saved yet. This build forgets your library when it closes." From PR 3, with a link: "Export your subscriptions" |
| Add, import | The same fact, before the listener confirms |
| Remove a show | Title: "Remove [show]?" Body names what is lost: the show, its Up Next entries, and played state and positions |
| Missing episode | "No longer in the feed" |
| Failed refresh | Spec 002's message for the category. For an address that began as `http` and can't be reached: "This show's server may not offer a secure connection." |
| Refresh of many shows | "[n] of [total]", then "[n] shows couldn't be refreshed", which opens the list |
| Private feeds in an export | "These shows have private addresses. Anyone who has the file could use them." with **Leave them out** (default), **Include them** and **Cancel** |
| No search results | "No matches in your library" |
| `LibraryUnavailable` | "Something went wrong and kora can't use this library. Close kora and open it again." |

## Files

| Step | Rule |
| --- | --- |
| Choose a file | OPML and XML files. Read once into memory; kora keeps no copy or bookmark |
| Over 10 MiB | Refused from its size, before reading |
| Save an export | Suggested name `kora subscriptions.opml`, without titles or dates |
| After saving, cancelling or failing, and at launch | kora's temporary directory is emptied |

## Left on the device

Nothing from the library. The Mac window isn't restored by the system, fields for
addresses and searches don't autocorrect, and no preference or activity records what
was open.
