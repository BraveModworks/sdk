# Gestures, tab actions, auto-hide and split view

Four host-owned policies cover features that people ask Brave for and that
other browsers already have. Use this guide to choose a policy, write its
payload and test it.

> **Offline preview.** You can write, test, pack and verify these packages
> today. No Brave host applies them yet. The mock runs the same decision code
> that a host would call, but it never opens a browser.

| You want | Template | Payload | Capability | Exclusive slot | Bundle |
| --- | --- | --- | --- | --- | --- |
| [Mouse gestures](#mouse-gestures) | `gestures` | `gestures.json` | `ui.gestures` | `mouse-gestures` | BMSDEV07 |
| [Mouse actions on tabs](#tab-mouse-actions) | `tab-actions` | `tab-actions.json` | `ui.tab-actions` | `tab-actions` | BMSDEV08 |
| [Bars that hide themselves](#bar-auto-hide) | `auto-hide` | `auto-hide.json` | `ui.auto-hide` | `bar-visibility` | BMSDEV09 |
| [Three or four tabs in split view](#split-view-tiling) | `split-view` | `split-view.json` | `ui.split-view` | `split-view` | BMSDEV10 |

Each policy has its own slot, so none of them competes with a `tab-strip` mod.

## Start a mod

Create a public GitHub repository, then run:

```sh
bms init gestures my-gestures <owner>/<repo> "My gestures" MIT
bms lint my-gestures
bms test --host mock my-gestures
```

Replace `gestures` with another template name from the table. To offer choices,
bind [complete alternatives](declarative-sdk.md#settings-bound-host-policy-alternatives)
to a grouped setting. All four policies support this.

## Mouse gestures

```json
{
  "schemaVersion": 1,
  "minStrokePx": 30,
  "strokes": [
    { "path": ["left"], "action": "goBack" },
    { "path": ["down", "right"], "action": "closeTab" }
  ],
  "rocker": { "leftThenRight": "goForward", "rightThenLeft": "goBack" },
  "wheel": { "up": "previousTab", "down": "nextTab" }
}
```

Declare at least one of `strokes`, `rocker` and `wheel`.

| Field | Meaning | Limits |
| --- | --- | --- |
| `minStrokePx` | Movement needed before a direction counts | 10–100 |
| `strokes` | Lines drawn while the right button is held | 1–16 unique paths |
| `strokes[].path` | `up`, `down`, `left` and `right` in drawing order | 1–4 turns, no direction twice in a row |
| `rocker` | Hold one mouse button and click the other | Both directions |
| `wheel` | Scroll while the right button is held | Both directions |

Actions: `goBack`, `goForward`, `reload`, `newTab`, `closeTab`,
`reopenClosedTab`, `previousTab`, `nextTab`, `scrollToTop`, `scrollToBottom`.

The whole path must match. A diagonal doesn't count as a direction, so an
unclear drawing does nothing. If nothing matches, the normal context menu opens.

## Tab mouse actions

```json
{
  "schemaVersion": 1,
  "doubleClick": { "action": "closeTab", "includePinned": false },
  "wheel": { "minIntervalMs": 80, "wrap": false, "reverse": false }
}
```

Declare `doubleClick`, `wheel` or both.

| Field | Meaning | Limits |
| --- | --- | --- |
| `doubleClick.action` | What a double-click on a tab does | `closeTab`, `reload` or `scrollToTop` |
| `doubleClick.includePinned` | Apply it to pinned tabs too | Default `false` |
| `wheel.minIntervalMs` | Shortest time between two switches | 0–500 |
| `wheel.wrap` | Continue from the last tab to the first | Default `false` |
| `wheel.reverse` | Swap the scroll direction | Default `false` |

A double-click on a tab button, such as close or mute, never counts. If the tab
strip overflows and Brave scrolls it with the wheel, Brave's behavior wins.

## Bar auto-hide

```json
{
  "schemaVersion": 1,
  "regions": ["toolbar", "bookmarkBar"],
  "revealZonePx": 4,
  "revealDelayMs": 100,
  "hideDelayMs": 600
}
```

| Field | Meaning | Limits |
| --- | --- | --- |
| `regions` | Bars to hide | `toolbar`, `bookmarkBar` or both |
| `revealZonePx` | Height of the area at the top edge that shows the bars | 1–16 |
| `revealDelayMs` | Time in that area before the bars show | 0–1000 |
| `hideDelayMs` | Time away from the bars before they hide | 200–5000 |

The toolbar shows which site you are on, so a package can't fully control it.
The bars always stay visible:

- for three seconds after the site changes
- while the keyboard focus is in the bars, or a menu is open
- while a permission prompt or security warning is open
- while a tab is being dragged
- when an accessibility setting or tool needs them

No field turns these rules off.

## Split view tiling

```json
{
  "schemaVersion": 1,
  "layout": "grid",
  "maxTabs": 4,
  "gapPx": 4,
  "minTileWidthPx": 320,
  "minTileHeightPx": 200,
  "swapByDrag": true
}
```

| Field | Meaning | Limits |
| --- | --- | --- |
| `layout` | `columns`, `rows` or `grid` | With three tabs in a grid, the last one fills the second row |
| `maxTabs` | Most tabs in one split | 3 or 4 |
| `gapPx` | Space between tiles | 0–16 |
| `minTileWidthPx` | Smallest tile width | 200–800 |
| `minTileHeightPx` | Smallest tile height | 160–600 |
| `swapByDrag` | Drop a tile on another to swap them | Default `false` |

Two tabs keep Brave's own split view. So does a window where a tile would be
smaller than the minimum.

## Test the behavior

Besides the usual `assert…` and `assert…Stock` steps, each policy has fixture
steps that check what it does. Use `null` when the browser should keep its own
behavior.

| Step | Checks |
| --- | --- |
| `assertGestureAction` | The action for a stroke, rocker or wheel `input` |
| `assertTabDecision` | The `decision` for a double-click or scroll `input` |
| `observeAutoHide` | Whether the bars are `visible` after an `observation` |
| `assertSplitTiles` | The `tiles` for an `area` and number of `tabs` |
| `assertSplitSwap` | The tile `order` after dropping `from` on `to` |

```json
{
  "op": "assertGestureAction",
  "input": { "type": "stroke", "points": [[400, 300], [340, 302]] },
  "action": "goBack"
}
```

Steps run in order. `observeAutoHide` keeps its state between steps, and `atMs`
must never go backwards. See the [example fixtures](../examples/fixtures) for
complete scenarios.

## What a host must do

A declaration isn't consent, and a decision isn't permission to act. Before a
host applies one of these policies, it must:

- get the user's grant for the exact package, and check its own Brave build
- keep stock behavior in private windows
- report real input only, and let a page keep input that it uses
- check the current window and tab again right before it acts
- run Brave's own command for an action, so that prompts such as "Leave site?"
  still appear
- report every reason to keep the bars visible, and drop the auto-hide session
  in full screen, on disable and when the grant is revoked
- show the site and focus of each split tab
- restore stock behavior when the mod is disabled

Packages can't supply URLs, page data, tab identities, shortcuts or code.
`bms gestures-policy`, `tab-actions-policy`, `auto-hide-policy` and
`split-view-policy` print the validated policy of a bundle as JSON. Like the
[other inspection commands](declarative-sdk.md#inspect-native-host-policies-for-developer-previews),
they never authorize activation.

## Why these four

We compared requests from Brave users with what other browsers offer, in
December 2026.

| Policy | Requested in | Available in |
| --- | --- | --- |
| Mouse gestures | [Issue 22416](https://github.com/brave/brave-browser/issues/22416), [forum](https://community.brave.app/t/add-native-customizable-mouse-gestures-to-improve-productivity-and-power-user-workflow/650088) | [Vivaldi](https://help.vivaldi.com/desktop/shortcuts/mouse-gestures/) |
| Tab mouse actions | [Issue 56185](https://github.com/brave/brave-browser/issues/56185), [forum](https://community.brave.app/t/switch-tabs-using-the-scroll-wheel-option/489012) | [Edge](https://learn.microsoft.com/en-us/deployedge/microsoft-edge-browser-policies/doubleclickclosetabenabled) (double-click) |
| Bar auto-hide | [Issue 40661](https://github.com/brave/brave-browser/issues/40661), [forum](https://community.brave.app/t/option-to-auto-hide-top-address-bar-toolbar-when-using-vertical-tabs-without-f11-fullscreen/654070) | [Zen](https://docs.zen-browser.app/user-manual/compact-mode) |
| Split view tiling | [Forum](https://community.brave.app/t/multiple-tab-splitting-support-2-tabs-and-hide-split-tab-ring-color-option/648626) | [Zen](https://docs.zen-browser.app/user-manual/split-view), [Vivaldi](https://help.vivaldi.com/desktop/tabs/tab-tiling/) |

Workspaces and link previews are also popular requests. They aren't here
because Brave is already building
[workspaces](https://github.com/brave/brave-browser/issues/54738) and
[Peek](https://github.com/brave/brave-core/pull/40973). Double-click to close a
tab also has an [open Brave pull request](https://github.com/brave/brave-core/pull/41056).
