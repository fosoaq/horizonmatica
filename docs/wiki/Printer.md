# Printer tab

[Back to the overview](Home.md)

The printer places missing blocks of the shown placements within reach, from the bottom up and only in the layers
shown. It needs a loaded schematic, and it is off each time you start the game.

> **On other people's servers, automatic placing may break the rules.** The legit style sends what a player's game
> sends, but no setting makes an automatic builder safe from a server's checks or from someone watching.

## Two styles

- **Legit** (default): builds as a person does. The view turns smoothly to a spot on a face, in the mouse's own steps;
  once the crosshair is on it the game's use button is pressed. Pauses differ, there are longer rests, a slot change
  takes a moment, and only what your crosshair can really click is placed (no air place).
- **Instant**: the older printer. The click carries its own look for one tick and the camera never moves. Faster, and
  easy for a server or a spectator to tell from a player.

In the Legit style the printer gives way to you: it waits while you move the mouse, hold a mouse button or (unless
set otherwise) walk. Turn to another part of the build and it goes on there.

| Control | Default | What it does | Command |
|---|---|---|---|
| **Printer: ON/OFF** | Off | Starts or stops building | `/hm printer [on\|off]`, key **K** |
| **Style** | Legit | Legit or Instant | `/hm printer style legit\|instant` |
| **Turns** | Camera | Camera: you see the view turn. Hidden: your camera stays yours and only others see the head turn; it places only while you stand still | `/hm printer look camera\|hidden` |
| **Preset: calm, Preset: brisk** | calm | Sets the pace settings below at once | `/hm printer preset calm\|brisk` |
| **Block every** | 5 ticks | Ticks between blocks, on top of the turning. Lower is faster | `/hm printer speed <ticks>` |
| **Varies by** | 2 ticks | How much that pause differs from block to block | |
| **Turn speed** | 330 deg/s | How fast the view turns | |
| **Builds within** | 200 deg | How wide an arc around where you pointed it builds. 360: all round | |
| **Slot change** | 5 ticks | Wait after taking another block in hand | |
| **Inventory** | 20 ticks | How long taking a stack from the inventory lasts | |
| **Rest every, Rest for** | 40 blocks, 30 ticks | A longer pause now and then. 0 blocks: never | |
| **After your input** | 20 ticks | How long it waits after you move the mouse or click | |
| **Reach** | 4.5 blocks | How far it places, from 1 to 6 blocks | `/hm printer reach <blocks>` |
| **Crouch** | At edges | Never, next to a drop, or always | |
| **Order** | In rows | Next to the block placed last, or nearest to your eyes | |
| **Builds while walking** | Off | Camera turns only. The camera then steers your walk as it turns | |
| **Uses the inventory** | On | In survival a block that is not in the hotbar is taken from the inventory: its stack is swapped into a hotbar slot (an empty one, or one with something the schematic no longer needs; never an enchanted tool). Off: only the hotbar is used | `/hm printer inventory [on\|off]` |
| **Air place (Instant)** | Off | Instant style only: when no neighbouring block can be clicked, it clicks the empty spot itself. Anti-cheat notices this | `/hm printer air [on\|off]` |

The pace settings apply to the Legit style; the Instant style uses **Block every**, **Reach**, **Air place** and
**Uses the inventory**. The tab also shows **Placed this session**, and a note on what the printer is doing or why it
is waiting.

## Good to know

- **Survival:** the blocks must be carried. With **Uses the inventory** off they must be in the hotbar, and
  the note says so when an item is only in the inventory.
- **Creative:** only the hotbar is used. The rest of the inventory stays as it is.
- **Order:** plain blocks first, then what carries or uses a signal, then what makes one, and observers last.
  Within that it goes from the bottom up, in each layer what you already hold first, nearest first.
- **Falling blocks** are only placed onto something. If they float in the schematic, the printer leaves them out.
- **Without air place,** only blocks next to a real block whose face you can see are tried. The rest are passed over
  at once until that changes, and the note in this tab counts them.
- **Logs, froglights and other pillars** get their direction from the clicked face alone. Without air place, a pillar
  with `axis=y` needs a real block above or below it, and `axis=x` or `axis=z` one on that side, with that face in view.
  So a pillar that should stand upright can't go on a block below it while your eyes are lower than that block's top.
  The note in this tab names such a block.
- **Plants** are placed by the item that grows them: seeds for wheat, bamboo for shoots and stalks. They count as correct
  at any stage of growth, so a bamboo shoot is fine where the schematic has a tall stalk with leaves.
- **Blocks it can't place as wanted from where you stand,** such as stairs that would face the wrong way, are not tried
  again until you move or a block next to them changes.
- **Fluids** are not placed. Blocks that can't be placed correctly from any reachable side are skipped, and the HUD
  says why.
- The printer pauses while [move mode](Keys.md#move-mode) is on. Hidden placements aren't printed.
