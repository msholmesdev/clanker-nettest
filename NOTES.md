<!-- What changed in each release, in players' words, the newest first (A139
of the engine). The release carries this file, and the launcher and the games
page show it beside the game. Players never see Next.

A change a player would notice adds its line under Next in the commit that
makes it: one line each, the game's words and not the code's, and no "we".
Before a release is tagged, `cargo ship notes v0.3` makes Next the notes of
v0.3, dated today, and commits nothing. -->

# Next

## Gameplay

## Interface

## Fixes

# v0.5 · 2026-12-03

## Interface

- Matches are found through the Clanker hub that every game shares, where friends' invites are too. Players on v0.4 or older no longer see these matches: update first.

# v0.4 · 2026-12-03

## Gameplay

- Up to four players in a match. The host can start once two are in, and a seat no one plays has no dot.
- When a player leaves, the match goes on for the others, however many there are.

## Interface

- Esc pauses the match for everyone and opens a menu; Resume from any player goes on.
- The match pauses by itself when a player leaves, so the rest can choose to go on or wait.
- A player who left can come back: their front lists Rejoin match, and the match pauses until they are in.

# v0.3 · 2026-12-02

## Fixes

- Two players whose computers run at slightly different speeds stay together in a match.

# v0.2 · 2026-12-02

- A build for Linux and the browser beside Windows.

# v0.1 · 2026-12-02

- The first release: two players meet and play a rollback match, with F3 showing how the link is doing.
