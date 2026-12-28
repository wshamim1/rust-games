# Rust Arcade

Twenty-four classic games in one window, written in Rust with
[macroquad](https://macroquad.rs).

![Menu](screenshots/menu.png)

## Play

```sh
cargo run --release
```

| Game | Goal | Controls |
| --- | --- | --- |
| Snake | Eat food without hitting a wall or yourself | Arrows to turn |
| Breakout | Clear the bricks; each level is faster | Left / Right to move, Space to launch |
| Blocks | Fill rows to clear them | Left / Right to move, Up to rotate, Down to soft drop, Space to hard drop |
| Asteroids | Shoot the rocks and don't crash | Left / Right to turn, Up to thrust, Space to fire |
| Invaders | Shoot the aliens before they land | Left / Right to move, Space to fire |
| Pong | Reach seven points before the computer | Up / Down to move |
| 2048 | Merge matching tiles to reach 2048 and beyond | Arrows to slide |
| Minesweeper | Open every cell without a mine | Click or Space to dig, right-click or F to flag, Arrows to move the cursor |
| Muncher | Eat every dot and avoid the ghosts; big dots let you eat them | Arrows to turn |
| Crossing | Dodge the traffic and ride the logs to all five homes | Arrows to hop |
| Flappy | Fly through the gaps | Space, Up or click to flap |
| Connect Four | Get four in a row before the computer | Left / Right to choose, Space or click to drop |
| Crates | Push every crate onto a target; fewer moves score more | Arrows to move, Space to undo, F to restart the level |
| Lander | Touch down on a pad slowly and upright | Left / Right to tilt, Up for thrust |
| Missiles | Shoot down missiles before they hit your cities | Mouse or Arrows to aim, click or Space to fire |
| Reversi | Trap and flip discs to hold more than the computer | Arrows to choose, Space or click to place |
| Bowling | Knock down the pins over ten frames | Swing your hand (see below), flick the mouse up, or Space for direction, power and throw |
| Basketball | Score all you can in 60 seconds; the hoop starts to move | Swing your hand, flick the mouse up, or hold Space and let go; Left / Right to move |
| Fruit Slicer | Slash the fruit, leave the bombs; three at once is a combo | Swipe your hand or the mouse, no button needed, or Arrows |
| Match Three | Swap gems to line up three or more; five gives an extra move | Drag a gem or click two; Space to pick and Arrows to swap |
| Air Hockey | Score seven goals before the computer | Mouse, hand or Arrows to move the mallet |
| Archery | Hit the middle from four distances; the arrow shows the wind | Aim, hold the button, Space or a pinch to pull, let go to shoot |
| Tower Stack | Drop each block on the last; what hangs over is cut off | Space, click or pinch to drop |
| Checkers | Capture every piece of the computer; captures are forced | Click a piece and its next square, or Arrows and Space |

`Tab` turns the menu's pages. WASD works in place of the arrows. In any game, `P` pauses, `Esc` returns to
the menu and `Enter` restarts after a game ends.

### Play with your hand

On a Mac, press `C` or click the Hand button on the menu to turn on the webcam,
and allow the camera when macOS asks. Then every game can be played by hand.
Pinching thumb and index finger is the action button.

| Where | Moving your hand | Pinching |
| --- | --- | --- |
| Menu, Minesweeper, Connect Four, Missiles, Reversi, Match Three, Air Hockey, Archery, Checkers | Moves a pointer | Clicks; hold to drag |
| Fruit Slicer | Moves the blade; only fast moves cut | Not needed |
| Bowling, Basketball | See below | |
| All other games | Works like a joystick: away from the middle is an arrow key | Space |

After a game ends, pinch to play again. The keyboard and mouse keep working, and
you need them for `Esc`, `P`, and the flags in Minesweeper.

To throw a ball, hold your hand low and still until the frame turns green, then swing it
up. The ball follows your hand left and right. A faster swing throws harder, and
a slanted one aims to that side.

Press `C` again for the next camera, and once more after the last to turn it
off. It stays on between games until then, and is always off when the arcade
starts. Pictures are examined on your computer and never saved or sent.

Best scores are saved in `highscores.txt` in the folder you run from.

| | |
| --- | --- |
| ![Snake](screenshots/snake.png) | ![Breakout](screenshots/breakout.png) |
| ![Blocks](screenshots/blocks.png) | ![Asteroids](screenshots/asteroids.png) |
| ![Invaders](screenshots/invaders.png) | ![Pong](screenshots/pong.png) |
| ![2048](screenshots/2048.png) | ![Minesweeper](screenshots/minesweeper.png) |
| ![Muncher](screenshots/muncher.png) | ![Crossing](screenshots/crossing.png) |
| ![Flappy](screenshots/flappy.png) | ![Connect Four](screenshots/connect-four.png) |
| ![Crates](screenshots/crates.png) | ![Lander](screenshots/lander.png) |
| ![Missiles](screenshots/missiles.png) | ![Reversi](screenshots/reversi.png) |
| ![Bowling](screenshots/bowling.png) | ![Basketball](screenshots/basketball.png) |
| ![Fruit Slicer](screenshots/fruit-slicer.png) | ![Match Three](screenshots/match-three.png) |
| ![Air Hockey](screenshots/air-hockey.png) | ![Archery](screenshots/archery.png) |
| ![Tower Stack](screenshots/tower-stack.png) | ![Checkers](screenshots/checkers.png) |

## Develop

```sh
cargo test                         # game rules, no window needed
cargo run --example screenshots    # regenerate the pictures above
```

To add a game, create a file in `src/games/`, implement the `Game` trait from
`src/lib.rs`, and add an entry to `ALL` in `src/games/mod.rs`. The menu
adds pages of twenty as needed; `Tab` turns them.
