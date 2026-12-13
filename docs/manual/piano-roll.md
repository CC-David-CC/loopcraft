# Piano roll

What you can do here: write and edit the notes of one channel in one pattern, with six tools, chord
stamps, a scale to snap to, a menu of note tools and a lane for velocity, pan and fine pitch.

Open it with <kbd>F7</kbd>, with **Piano roll** in a channel's menu in the rack, or by clicking a
channel's note miniature. It edits the selected channel in the selected pattern.

![The piano roll with the demo song's lead melody: keys at the left, notes on the grid, velocity stems underneath](images/piano-roll.png)

## The bar above the grid

| Control | What it does |
|---|---|
| Six tool buttons | Draw, paint, delete, mute, select, slice |
| Channel box | The channel being edited. Pick another without leaving the piano roll |
| Root and scale boxes | The scale tinted on the keys and rows. Click for the next, right-click for the one before |
| **Snap** | Notes drawn and moved land on the tinted scale |
| **Ghosts** and the padlock | Show the pattern's other channels faintly behind the grid. With the padlock off, a click on a ghost note switches to its channel |
| **Stamp** | A chord, or a run up the scale, that the draw tool lays down |
| **View** | Zoom to the pattern or the selection, taller or shorter keys, velocity shading, clear the time selection |
| **Tools** | The note tools |

## Tools

| Tool | What it does |
|---|---|
| Draw | Click to add a note. Drag a note to move it, drag its right edge to resize it. Right-click a note to delete it |
| Paint | Drag to lay down a run of notes on the snap grid |
| Delete | Click or drag over notes to remove them |
| Mute | Click a note to silence it or bring it back |
| Select | Drag a box around notes; click one to pick it |
| Slice | Click a note to cut it in two |

With Draw, Paint or Select, the pointer over a note's right edge turns into a left-right arrow: drag
it to change the note's length. The new length shows see-through, ending on the grid line nearest
the pointer, until you let go. A selected note takes the whole selection with it, every note longer
or shorter by as much, and no note gets shorter than one grid cell (<kbd>Alt</kbd> ignores snap). Let
go on the grid line you began on, or press <kbd>Esc</kbd>, and nothing changes. The whole drag is one
undo step.

Click a key at the left to hear it.

## Selection and clipboard

With notes selected:

- <kbd>Shift</kbd>+<kbd>Up</kbd> / <kbd>Down</kbd> moves them a semitone,
  <kbd>Ctrl</kbd>+<kbd>Up</kbd> / <kbd>Down</kbd> an octave.
- <kbd>Ctrl</kbd>+<kbd>C</kbd>, <kbd>Ctrl</kbd>+<kbd>X</kbd>, <kbd>Ctrl</kbd>+<kbd>V</kbd> copy, cut and
  paste. Paste puts the notes back where they were copied from, so move them afterwards.
- <kbd>Ctrl</kbd>+<kbd>D</kbd> duplicates them right after themselves. With nothing selected it
  duplicates the whole pattern's notes, doubling its length.
- <kbd>Delete</kbd> removes them.
- <kbd>Ctrl</kbd>+<kbd>A</kbd> selects all, <kbd>Ctrl</kbd>+<kbd>I</kbd> inverts the selection.

Undo clears the selection.

## Time selection

Drag along the ruler to select a stretch of time. The note tools and Select all then act on the
notes inside it. **View ▸ Clear the time selection** removes it. A click on the ruler places the
step-edit cursor (see [Recording](recording.md)); the flag on the ruler marks the pattern's end.

## Stamps and scales

Choose a chord from **Stamp**, and the draw tool lays the whole chord down from the key you click.
The outline under the pointer shows what a click will add. **Scale** in the same list lays a run up
the tinted scale.

Pick a root and a scale and its notes are tinted on the keys and across the grid. With **Snap** on,
notes you draw or move land on the scale.

![A C major scale tinted on the grid, a time selection on the ruler, and the outline of a major chord stamp under the pointer](images/piano-roll-scale.png)

Scales: major, minor, dorian, phrygian, lydian, mixolydian, harmonic minor, major and minor
pentatonic, blues.

## The Tools menu

The tools act on the selected notes; with none selected, on the time selection; with neither, on
every note.

![The Tools menu of the piano roll](images/piano-roll-tools.png)

| Item | What it does |
|---|---|
| Quantize (<kbd>Ctrl</kbd>+<kbd>Q</kbd>) | Moves note starts onto the grid |
| Legato (<kbd>Ctrl</kbd>+<kbd>L</kbd>) | Stretches each note to the next |
| Chop (<kbd>Ctrl</kbd>+<kbd>U</kbd>) | Cuts long notes into repeated short ones |
| Glue | Joins touching notes of one key |
| Chord | Builds a chord on each note: major, minor, diminished, augmented, sus2, sus4, major 7, minor 7, dominant 7, power |
| Flip | Mirrors the notes in time or in pitch |
| Limit to scale | Moves notes onto the tinted scale |
| Quantize…, Staccato…, Arpeggiate…, Strum…, Chop…, Thin out…, Randomize… (<kbd>Alt</kbd>+<kbd>R</kbd>), Humanize…, Scale levels…, LFO… | The same kind of tool with a dialog for its settings |
| Mute or unmute, Slide on or off | Per-note switches. A slide note glides the note it overlaps to its pitch |
| Transpose, Length…, Fine pitch… | Semitones, a fixed length in ticks, cents |
| Properties… | The note properties dialog |
| Select all, Invert selection | |

A dialog shows the tool's settings with small buttons to step each value, says what it will act on,
and has **Apply** (<kbd>Enter</kbd>) and **Close** (<kbd>Esc</kbd>). Apply is one undo step.

![The Arpeggiate dialog](images/piano-roll-dialog.png)

## Note properties

Double-click or <kbd>Alt</kbd>+click a note, or choose **Tools ▸ Properties…**, for its velocity, pan, fine pitch in
cents, start and length in ticks, and its mute and slide switches. With several notes selected the
dialog changes them all by the amounts you set.

![The note properties dialog for one note](images/piano-roll-properties.png)

## The event lane

The strip under the grid shows one stem per note. Drag a stem's handle up or down. The button at its
left chooses what the stems show (**Velocity**, **Pan** or **Fine pitch**) and offers **LFO…** and
**Scale levels…** to shape them across many notes.

Notes are shaded by velocity; **View ▸ Velocity shading** switches that off.

## From the keyboard

With the keyboard on the grid (<kbd>Tab</kbd> to it, or <kbd>Ctrl</kbd>+<kbd>F6</kbd> to the piano
roll and <kbd>Tab</kbd> on), a cursor a snap step wide stands on one key. The arrows move it
(<kbd>Ctrl</kbd>: a bar, an octave), <kbd>Enter</kbd> or <kbd>Insert</kbd> writes a note there as
long as the last one drawn, <kbd>Delete</kbd> removes the note under it, <kbd>Shift</kbd>+arrows
select, <kbd>Alt</kbd>+arrows move the selection and <kbd>+</kbd> and <kbd>−</kbd> make it longer
or shorter. The full table is under [Keyboard and screen readers](interface.md#keyboard-and-screen-readers).

## Known limits

- Times in the dialogs are in ticks: 96 to a quarter note, 24 to a sixteenth.
- The keyboard's cursor writes plain notes: stamps, the scale snap, velocity and the event lane
  are the pointer's.
- Arpeggiate works on chords; on single notes it changes nothing.
- No per-note filter or release settings.
- Nothing can be dropped onto the piano roll from the browser.
