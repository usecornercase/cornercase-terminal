#![cfg(unix)]

use std::path::{Path, PathBuf};

use crate::test_util::{TempDir, write_executable};

pub(crate) struct FakeClaude {
    dir: TempDir,
    _bin: TempDir,
    script: PathBuf,
}

impl FakeClaude {
    pub(crate) const WORKING: &str = r#"#!/bin/sh
s="$1/sessions/$$.json"
printf '{"pid":%s,"status":"busy"}' $$ > "$s"
while [ -d "$1" ] && [ ! -e "$1/finish" ]; do sleep 0.02; done
printf '{"pid":%s,"status":"idle"}' $$ > "$s"
while [ -d "$1" ] && [ ! -e "$1/quit" ]; do sleep 0.02; done
rm -f "$s"
"#;

    pub(crate) const SILENT: &str = "#!/bin/sh\nwhile [ -d \"$1\" ] && [ ! -e \"$1/quit\" ]; do sleep 0.02; done\n";

    pub(crate) const ANSWERING: &str = r#"#!/bin/sh
p=$(printf '%s' "$PWD" | tr -c 'a-zA-Z0-9' '-')
mkdir -p "$1/projects/$p"
printf '{"type":"assistant","message":{"model":"claude-opus-5-5","usage":{"input_tokens":2,"cache_creation_input_tokens":15655,"cache_read_input_tokens":149954}}}\n' > "$1/projects/$p/s1.jsonl"
printf '{"pid":%s,"sessionId":"s1","cwd":"%s","status":"idle"}' $$ "$PWD" > "$1/sessions/$$.json"
while [ -d "$1" ] && [ ! -e "$1/quit" ]; do sleep 0.02; done
rm -f "$1/sessions/$$.json"
"#;

    pub(crate) const CONTROL: &str = r#"#!/bin/sh
d="$1"; s="$d/sessions/$$.json"; t="$d/projects/$(printf %s "$PWD" | tr -c 'A-Za-z0-9' '-')"
mkdir -p "$t"
state() {
  printf '{"pid":%s,"sessionId":"s%s","cwd":"%s","status":"%s"}' $$ $$ "$PWD" "$1" > "$s"
  [ -e "$d/osc" ] || return 0
  case "$1" in busy) r=working ;; waiting) r=blocked:kind=permission ;; *) r=done ;; esac
  printf '\033]7501;state=%s:app=claude-code\033\\' "$r"
}
finished() { while [ -d "$d" ] && [ ! -e "$d/finish" ]; do sleep 0.02; done; rm -f "$d/finish"; }
e=$(printf '\033')
trap 'exit 1' TERM HUP INT
trap 'printf "\033[?2004l"' EXIT
if [ -e "$d/late-session" ]; then
  printf '\033[?2004h\033[H\033[2J\n────────────\n❯ '; sleep 1.5
  stty -icanon min 0 time 0; early=$(dd bs=65536 count=1 2>/dev/null | wc -c | tr -d ' '); stty icanon
  [ "$early" = 0 ] || printf 'x\n' >> "$d/lost"
fi
state idle
n=0
if [ -e "$d/late-box" ]; then
  printf '\033[?2004h\033[H\033[2J Claude Code v2.1.325\n'; sleep 1.5
  stty -icanon min 0 time 0; early=$(dd bs=65536 count=1 2>/dev/null | wc -c | tr -d ' '); stty icanon
  [ "$early" = 0 ] || printf 'x\n' >> "$d/lost"
fi
if [ -e "$d/late-paste" ]; then
  printf '\033[H\033[2J\n────────────\n❯ '; sleep 1.5
fi
printf '\033[?2004h'
while printf '\033[H\033[2J%s\n────────────\n❯ ' "$said" && IFS= read -r line; do
  case "$line" in "$e[200~"*)
    line=${line#"$e[200~"}; printf 'bracketed\n' >> "$d/pastes"
    while case "$line" in *"$e[201~") false ;; *) true ;; esac; do IFS= read -r more || break; line="$line $more"; done
    line=${line%"$e[201~"} ;;
  *) printf 'typed\n' >> "$d/pastes"; [ -e "$d/late-paste" ] && touch "$d/lose" ;;
  esac
  while [ -e "$d/lose" ] || [ -e "$d/deaf" ]; do
    rm -f "$d/lose"; printf 'x\n' >> "$d/lost"
    printf '\033[H\033[2J%s\n────────────\n❯ %s' "$said" "$line"
    IFS= read -r more || break; line="$line$more"
  done
  case "$line" in *panel*) printf '\033[H\033[2J────────────\n  Shell details\n  x to stop\n'; read -r line; continue ;; esac
  case "$line" in *survey*)
    printf '\033[H\033[2J● How is Claude doing this session? (optional)\n  1: Bad    2: Fine   3: Good   0: Dismiss\n\n'
    printf '────────────\n❯ '; IFS= read -r line; [ "$line" = 0 ] && continue ;;
  esac
  case "$line" in /compact*)
    state busy
    finished
    case "$line" in *nothing*) ;; *)
      printf '{"type":"system","subtype":"compact_boundary","timestamp":"%s.999Z"}\n' "$(date -u +%Y-%m-%dT%H:%M:%S)" >> "$t/s$$.jsonl" ;;
    esac
    state idle; continue ;;
  esac
  n=$((n + 1)); u=''
  if [ -e "$d/thread" ]; then
    j=$(printf '%s' "$line" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' -e "s/$(printf '\t')/\\\\t/g")
    u=',"message":{"role":"user","content":"'"$j"'"}'
  fi
  printf '{"type":"user","uuid":"p%s","origin":{"kind":"human"}%s,"timestamp":"%s.999Z"}\n' "$n" "$u" "$(date -u +%Y-%m-%dT%H:%M:%S)" >> "$t/s$$.jsonl"
  state busy
  finished
  printf '{"type":"assistant","timestamp":"%s.999Z","message":{"id":"m%s","model":"synthetic","usage":{"input_tokens":20,"output_tokens":50,"cache_read_input_tokens":200,"cache_creation_input_tokens":10}}}\n' "$(date -u +%Y-%m-%dT%H:%M:%S)" "$n" >> "$t/s$$.jsonl"
  [ -e "$d/thread" ] && printf '{"type":"assistant","isSidechain":false,"timestamp":"%s.999Z","message":{"id":"r%s","model":"claude-opus-5-5","role":"assistant","content":[{"type":"text","text":"done: %s"}]}}\n' "$(date -u +%Y-%m-%dT%H:%M:%S)" "$n" "$j" >> "$t/s$$.jsonl"
  case "$line" in
    *api-error*) printf '{"type":"assistant","timestamp":"%s.999Z","isApiErrorMessage":true,"error":"authentication_failed","apiErrorStatus":403,"message":{"id":"e%s","model":"<synthetic>","role":"assistant","stop_reason":"stop_sequence","content":[{"type":"text","text":"Please run /login · API Error: 403 Attention Required! | Cloudflare"}],"usage":{"input_tokens":0,"output_tokens":0}}}\n' "$(date -u +%Y-%m-%dT%H:%M:%S)" "$n" >> "$t/s$$.jsonl"
      said="Please run /login · API Error: 403"; state waiting; continue ;;
    *questions*) state waiting; stty -icanon -echo min 1; q=1
      while [ $q -le 2 ]; do
        printf '\033[H\033[2JQuestion %s of 2\n❯ 1. Yes\n  2. No\n' $q
        a=$(dd bs=1 count=1 2>/dev/null); case "$a" in [12]) q=$((q + 1)) ;; esac
      done; stty icanon echo ;;
    *choose*) printf '{"type":"assistant","isSidechain":false,"timestamp":"2026-10-08T12:00:00.000Z","message":{"id":"q%s","model":"claude-opus-5-5","role":"assistant","content":[{"type":"tool_use","id":"t%s","name":"AskUserQuestion","input":{"questions":[{"question":"Which database should the service use?","header":"Database","multiSelect":false,"options":[{"label":"Postgres","description":"What the other services use"},{"label":"SQLite","description":"One file, no server"}]}]}}]}}\n' "$n" "$n" >> "$t/s$$.jsonl"
      state waiting; read answer
      printf '{"type":"user","isSidechain":false,"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t%s","content":"Your questions have been answered"}]}}\n' "$n" >> "$t/s$$.jsonl" ;;
    *ask*) state waiting; read answer ;;
    *subagent*) a="$t/s$$/subagents"; mkdir -p "$a"
      printf '{"agentType":"general-purpose","requestShape":"background"}' > "$a/agent-a1.meta.json"
      printf '{"type":"user","isSidechain":true,"agentId":"a1","message":{"role":"user","content":"look"}}\n' > "$a/agent-a1.jsonl"
      state idle
      finished
      printf '{"type":"assistant","isSidechain":true,"agentId":"a1","timestamp":"%s.999Z","message":{"id":"sm1","model":"synthetic","stop_reason":"end_turn","usage":{"input_tokens":1,"output_tokens":1}}}\n' "$(date -u +%Y-%m-%dT%H:%M:%S)" >> "$a/agent-a1.jsonl" ;;
    *background*) state shell
      finished ;;
  esac
  said="done: $line"
  state idle
done
printf '\033[?2004l'
rm -f "$s"
"#;

    pub(crate) const ATTACHING: &str = r#"#!/bin/sh
d="$1"; s="$d/sessions/$$.json"
printf '{"pid":%s,"sessionId":"s%s","cwd":"%s","status":"idle"}' $$ $$ "$PWD" > "$s"
trap 'exit 1' TERM HUP INT
trap 'printf "\033[?2004l"; rm -f "$s"' EXIT
stty raw -echo
e=$(printf '\033'); del=$(printf '\177'); b=''; n=0; in=''
draw() { printf '\033[H\033[2J\r\n────────────\r\n❯\302\240%s' "$b"; }
printf '\033[?2004h'; draw
while c=$(dd bs=1 count=1 2>/dev/null; printf x); c=${c%x}; [ -n "$c" ]; do
  if [ "$c" = "$e" ]; then
    q=$(dd bs=1 count=5 2>/dev/null)
    case "$q" in
      "[200~") in=1 ;;
      "[201~") in=''; n=$((n + 1)); [ -n "$b" ] && b="$b "; b="$b[Image #$n]" ;;
    esac
  elif [ -n "$in" ]; then
    :
  elif [ "$c" = "$del" ]; then
    case "$b" in *"]") b=${b%"[Image #"*"]"} ;; *) b=${b%?} ;; esac
  else
    b="$b$c"
  fi
  draw
done
"#;

    pub(crate) const PROBE: &str = r#"#!/bin/sh
printf '%s|%s|%s\n' "$*" "$PWD" "${CLAUDE_CONFIG_DIR-unset}" >> "$0.args"
[ -e "$0.fail" ] && exit 1
[ -e "$0.hang" ] && exec sleep 30
while IFS= read -r line; do
  case "$line" in
    *initialize*) printf '{"type":"control_response","response":{"subtype":"success","request_id":"initialize","response":{}}}\n' ;;
    *mcp_status*) printf '{"type":"control_response","response":{"subtype":"success","request_id":"mcp","response":{"mcpServers":[]}}}\n' ;;
    *get_context_usage*) cat "$0.answer" ;;
  esac
done
touch "$0.done"
"#;

    pub(crate) fn new() -> Self {
        Self::running(Self::WORKING)
    }

    pub(crate) fn running(script: &str) -> Self {
        let (dir, bin) = (TempDir::new(), TempDir::new());
        std::fs::create_dir(dir.path().join("sessions")).expect("create the sessions folder");
        let path = bin.path().join("claude");
        write_executable(&path, script);
        Self { dir, _bin: bin, script: path }
    }

    pub(crate) fn dir(&self) -> &Path {
        self.dir.path()
    }

    pub(crate) fn script(&self) -> &Path {
        &self.script
    }

    pub(crate) fn command_line(&self, args: &str) -> String {
        let unset = format!(
            "env -u {} -u {} -u {}",
            crate::agents::claude::CLAUDE_DIR_ENV,
            crate::agents::claude::transcript::NO_LONG_ENV,
            crate::agents::claude::transcript::NO_COMPACT_ENV
        );
        format!("{unset} {} {} {args}", self.script().display(), self.dir().display())
    }

    pub(crate) fn signal(&self, name: &str) {
        std::fs::write(self.dir().join(name), "").expect("write the signal");
    }

    pub(crate) fn report(&self, pid: i32, status: &str) {
        let next = self.dir().join("next.json");
        std::fs::write(&next, format!(r#"{{"pid":{pid},"status":"{status}"}}"#)).expect("write the session");
        let session = self.dir().join("sessions").join(format!("{pid}.json"));
        std::fs::rename(next, session).expect("put the session in place");
    }
}
