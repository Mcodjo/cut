# Sub-agents: motion components in parallel

The main session is the supervisor. It plans the beats, owns `spec.js` and runs every engine step. Each sub-agent builds ONE motion component, all of them at the same time, so a short full of custom UI takes the time of its slowest component instead of the sum of all of them. With one or two components, or where sub-agents are not available, the supervisor builds them itself, one after the other, with the same rules ([component-rules.md](component-rules.md)).

## Who does what

| | supervisor (main session) | sub-agent (one per component) |
|---|---|---|
| reads | words, transcript, style, the whole spec | only its prompt and the files it names |
| writes | `source/spec.js` (the only writer), `About.md`, `Roadmap.md` | `source/<name>.html`, `assets/<name>.mov` or `.mp4`, `stills/<name>-*` |
| runs | `prepare`, `stills`, `render`, `audio`, `final` | `short.mjs capture` on its own page only |

A sub-agent never edits `spec.js`, `style.json`, the engine or another component's files, and never runs `prepare`, `render`, `audio` or `final`. A sub-agent cannot launch its own sub-agents.

## What is a component

Anything the scene library cannot draw well, written as an HTML page and turned into a clip by `short.mjs capture`:

- a real app played in its own UI: a terminal typing a command, a chat answering, the Instagram comments of a CTA, a dashboard filling, a phone notification. A finger or a cursor does the actions. Every UI and motion design text (titles, labels, tags, counters included, captions excepted) uses the style's fonts (`display.font` for titles, `font.family` for the rest: Bricolage Grotesque in the plein-ecran look), loaded by name; the fonts the engine adds to the page are listed in [component-rules.md](component-rules.md). The Apple SF fonts (design-system "Type") exist only on a Mac: use them only when the style names them;
- a software idea played in a recreated UI that acts: code that scrolls then blacks out line by line, a lock that closes, a price that drops to 0 under a stamp; a platform named with a number in its real interface (the GitHub repo page, its stars curve, the Star button filling);
- the hook's mini story: 2 or 3 acts with a reversal, several layers, an impact on each keyword, the payoff as a badge (e.g. the big apps crush the viewer's app under a REPLACED stamp, the story flips on the turning word, the viewer's app becomes the giant);
- a fun illustration that acts: a mascot, an object or a character that does something, with a new action every 2 to 3 s;
- a chart or a diagram, drawn and animated in code (a curve that draws, bars that fill), never a still.

A component never pastes a screenshot or a generated image as the beat: the motion is written in code. A screenshot is a reference to rebuild in HTML; a generated illustration is a layer that moves and acts inside the page.

The engine-native beats (cards, tiles, counters, `term`, texts, `board`) stay with the supervisor: writing them in `spec.js` is faster than a round trip.

## The supervisor's loop

1. Read `files/words.md` and plan every beat (SKILL step 3).
2. List the components. For each one, write down:
   - the beat id;
   - its SHORT start and end;
   - its size: `1080x1920 --alpha` for an `overlay` over the camera, the card's own size for an actor on the paper;
   - the spoken words over it with their τ (short time of the word minus the component's short start);
   - the assets it needs (logos in `assets/logos/`, the avatar, a reference image of a real UI to rebuild: never an image to paste).
3. Launch one sub-agent per component in ONE message: several Agent calls, each in the background, general-purpose type. A faster model is enough for a component (`model: "sonnet"`); the supervisor keeps its own. Up to about 6 at a time; past that, give one agent 2 small components.
4. While they work, write the engine-native beats, run `prepare`, then stills on those beats.
5. When a report lands, wire the clip in:
   - add `media: { <id>: { src: 'assets/<name>.mov', width: 1080, alpha: true } }` plus an `overlay` scene, or an actor with `media` for a card; Never two full-frame overlays on the same frame (at a cut both pieces would draw the frame and every soft shadow would double and blink): the engine's `linkScenes` stops an overlay where the next one starts, and `node <skill>/engine/tools/overlap-check.mjs <project>` must print `0 double-drawn` before every render;
   - turn each reported event τ into `sfx.extra` (short time = component start + τ, then back to source time through `words.md`);
   - rerun `prepare` (the media cache follows the file, so a recaptured clip is picked up), then stills on that beat.
6. To fix a component, send a message to the same agent (it keeps its context and its page). Never start a new agent for a fix.
7. On a review round, use one agent per comment that needs a new or reworked component. The supervisor applies the cut, text and timing comments itself.

## Prompt template (one per component)

Before launching, copy [component-rules.md](component-rules.md) to `<project>/files/beats/RULES.md`, fill its first part (paths, style, stage, real data, assets) and write `files/beats/<id>.txt` for each beat (timings, `τ=word`). The shared rules live there once; each prompt only holds its beat. The agent sees nothing of the conversation: absolute paths, real values.

```text
You build ONE motion component of the short <slug>. First read, fully, <absolute project path>/files/beats/RULES.md (all rules apply, it points you to the style) and your timing file files/beats/<id>.txt. Your id: `<id>` (source/<id>.html -> assets/<id>.mov). Duration: <dur> s.

Words (τ): <the τ=word line of <id>.txt>

Staging: <the beat's own mise en scène, different from its neighbours: the object or UI, what it does, act by act, each action on its word with its τ, what the viewer must feel>.
<Starting point if any: `node <skill>/engine/motion.mjs use <project> <model> --as <id>` (a model saved in video-agent/motion/), or an existing page to rework, e.g. <skill>/examples/plein-ecran-archives/source/manuscrit.html.>
<Leave-free zones specific to this beat, if any.> Report the events with τ.
```

## Example

A comment CTA: `source/ig-reel.html` draws the Instagram Reels UI over the full-screen camera. A finger taps the comments, the word is typed and posted, then the DM notifications drop in. `capture --alpha` turns it into `assets/ig-reel.mov`, the supervisor wires it as an `overlay` scene and puts its taps and posts in `sfx.extra`.
