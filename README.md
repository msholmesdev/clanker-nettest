# Net Test

A dull game of two to four players, made with the Clanker engine to try one
thing: a rollback match from player to player, over iroh, between machines on
different networks, and what it does when a player leaves and comes back.

Each player is a dot. WASD or the arrows move it, the mouse aims it, and the
mouse button or Space shoots. Green chasers walk at the nearest player. Nobody
wins. The mouse is part of every input, so each machine guesses the other
player's input wrong every frame and steps the game again as deep as the link
is late, and the chasers make each of those steps cost something.

## The test

1. Both players get the launcher from
   <https://github.com/msholmesdev/clanker-games/releases/latest>, start it,
   and choose `Sign in`. Windows warns about a program that is not signed:
   `More info`, then `Run anyway`.
2. Both install and start `Net Test` from the launcher's list.
3. One chooses `Host a match`. The others choose the `Join match N` that then
   appears. The match begins when four are in, or when the host chooses
   `Start with N players` once two are. The screen says `Connecting you to
   each other...`, and the match begins.
4. Both press F3. Under the frame's time it shows the match's numbers:
   - `steps max`: the longest time one display frame's steps took.
   - `again N a frame  deepest N`: the frames stepped again each display frame,
     and the most at once. 12 is the most there can be.
   - `waited N  drift N`: display frames the game stood still for the other
     player, and frames it waited to stay level with them.
   - `player 2 straight 34 ms` or `relay`: how the other player is reached, and
     the round trip.
5. Play for ten minutes. Move the mouse about. Press 4, 5 and 6 for 800, 1200
   and 1600 chasers, and 3 for 400 again; any player's digit sets it for
   all.
6. Esc pauses the match for everyone, and `Resume` on any machine goes on.
   Then one player closes the window: the others pause by themselves. They
   start Net Test again, choose `Rejoin match N` on its front, and play on
   from where the others stood once it says so; `Resume` goes on.
7. Afterwards each sends the file `match.txt` from
   `%APPDATA%\Clanker\saves\nettest` on Windows, or
   `~/.local/share/clanker/saves/nettest` on Linux. It has a line of those
   numbers each half second.

What would be wrong: `The players' games differ since frame N` over the
picture, `Waiting for player 2` for more than a moment, a match that never
gets past `Connecting you to each other...`, a player who chose `Rejoin match
N` and never got back in, or a picture that stutters.

## Making it

It is built beside the engine, `../clanker-engine`, which it uses by path.
`cargo test`, `cargo sim run --input "right:60 | a:60" --shot end`,
`cargo play`, and `cargo ship` for the zips. `AGENTS.md` has the rest.
