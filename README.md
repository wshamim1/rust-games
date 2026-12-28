# Rust Arcade

Twelve classic games in one window, written in Rust with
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

WASD works in place of the arrows. In any game, `P` pauses, `Esc` returns to
the menu and `Enter` restarts after a game ends.

Best scores are saved in `highscores.txt` in the folder you run from.

| | |
| --- | --- |
| ![Snake](screenshots/snake.png) | ![Breakout](screenshots/breakout.png) |
| ![Blocks](screenshots/blocks.png) | ![Asteroids](screenshots/asteroids.png) |
| ![Invaders](screenshots/invaders.png) | ![Pong](screenshots/pong.png) |
| ![2048](screenshots/2048.png) | ![Minesweeper](screenshots/minesweeper.png) |
| ![Muncher](screenshots/muncher.png) | ![Crossing](screenshots/crossing.png) |
| ![Flappy](screenshots/flappy.png) | ![Connect Four](screenshots/connect-four.png) |

## Develop

```sh
cargo test                         # game rules, no window needed
cargo run --example screenshots    # regenerate the pictures above
```

To add a game, create a file in `src/games/`, implement the `Game` trait from
`src/lib.rs`, and add an entry to `ALL` in `src/games/mod.rs`. The menu has
room for twelve entries, so adjust `src/menu.rs` for a thirteenth.
