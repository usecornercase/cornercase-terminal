pub(in crate::cli) const PASTE_FILE_HELP: &str =
    "Keeps a file of the machine you run this on in the server's state folder and pastes its path into the \
pane, followed by a space (bracketed when the program asked for pastes so), so an agent there can open it. With \
--remote DESTINATION the file goes to that machine through ssh: a screenshot on your laptop becomes a path the \
agent on that machine can read.

FILE is read here, up to 32 MB; without it, or with -, standard input is, and an empty one is refused. The name \
there is --name, else FILE's name, cleaned to letters, digits and . _ + - so the path needs no quoting; a name \
without an extension gets an image's own (png, jpg, gif, webp, bmp, ico), told by its first bytes. Each file gets \
a folder of its own in pasted/, next to the server's session.json: it is removed when the pane closes, and what an \
earlier server left there after 7 days. Prints the path; --json prints the pane, the path, the file's bytes and \
`paste`, a number.

The pane then counts as having a draft, so a `send` waits for it as for a person's. Pass that `paste` to \
`send --after-paste` to send the text that goes with the file: once per file when you pasted several.

--undo takes a pasted file back: FILE is then the `path` that paste answered, a path of the server's machine. \
cornercase erases it from the pane's input and removes its folder, but only while it is still the pane's draft \
and nothing came after it: the last file pasted there, with nothing typed, sent or pressed since. In a program \
whose input it cannot read (anything but Claude Code) it must be the only pasted file. Otherwise nothing is touched and it says \
why; --json prints `pane`, `path`, `removed` and `why` (unknown, not-draft, typed, not-last, not-alone, \
not-shown) and exits 0 either way. Right after the paste, Claude Code may not have drawn the file's \
`[Image #N]` yet, and the undo answers not-shown and leaves it: wait for it to show, then take it back again.

Like `input`, it pastes whatever the program in the pane is doing: a dialog or a question there gets the path too.

--boot BOOT says which run of the server the pane id is from: `boot` in `status --json`, or in a machine's \
entry there. Ids last one run, so a server that restarted since refuses, nothing is kept there or pasted, and \
the command prints why and exits with 4.

Examples:
  cornercase --remote devbox paste-file --pane 12 ~/Desktop/shot.png
  cornercase --remote devbox paste-file --pane 12 ~/Desktop/shot.png --boot 4242-1700000000
  pngpaste - | cornercase --remote devbox paste-file --pane 12
  wl-paste --type image/png | cornercase --remote devbox paste-file --pane 12 --name error.png
  id=$(cornercase paste-file --pane 12 shot.png --json | jq .paste)
  cornercase send --pane 12 --after-paste \"$id\" --enter 'what is this?'
  path=$(cornercase paste-file --pane 12 shot.png)
  cornercase paste-file --undo --pane 12 \"$path\"";
