#!/usr/bin/env bash
# Claude Code status line: repo:branch | model effort | ctx % used | 5h % left | week % left
# Pure bash (no jq) so it runs the same on macOS, Linux and Windows (Git Bash).
# Helpers return through REPLY instead of $(...) because every subshell is a
# slow fork under Git Bash; only cat and git run as separate processes.
input=$(cat)

ws='[[:space:]]*'
str='"((\\.|[^"\\])*)"'
num='([0-9.]+)'
flat='\{([^{}]*)\}'                # an object with no nested objects
nested='\{(([^{}]|\{[^{}]*\})*)\}' # an object with one level of nesting

# get <json> <key> <value-pattern>: REPLY = first capture of "key": value, or empty
get() {
  local re="\"$2\"$ws:$ws$3"
  REPLY=
  [[ $1 =~ $re ]] && REPLY=${BASH_REMATCH[1]}
}

# shallow <json>: REPLY = json without its nested objects
shallow() {
  local re='\{[^{}]*\}'
  REPLY=$1
  while [[ $REPLY =~ $re ]]; do REPLY=${REPLY/"${BASH_REMATCH[0]}"/}; done
}

# unescape: undo JSON \" and \\ in REPLY
unescape() {
  REPLY=${REPLY//\\\"/\"}
  REPLY=${REPLY//\\\\/\\}
}

get "$input" current_dir "$str"; unescape; dir=$REPLY
[ -z "$dir" ] && { get "$input" cwd "$str"; unescape; dir=$REPLY; }
get "$input" model "$flat"; get "$REPLY" display_name "$str"; unescape; model=$REPLY
get "$input" effort "$flat"; get "$REPLY" level "$str"; effort=$REPLY # absent if the model has no effort levels
get "$input" context_window "$nested"; shallow "$REPLY"; get "$REPLY" used_percentage "$num"; ctx=$REPLY
get "$input" rate_limits "$nested"; limits=$REPLY
get "$limits" five_hour "$flat"; get "$REPLY" used_percentage "$num"; five=$REPLY
get "$limits" seven_day "$flat"; get "$REPLY" used_percentage "$num"; week=$REPLY

# Soft truecolor palette (Catppuccin Macchiato), like Codex's muted pastels.
rgb() { REPLY=$'\e[38;2;'"$1;$2;$3m"; }
reset=$'\e[0m'
rgb 110 115 141; dim=$REPLY      # overlay: labels and separators
rgb 202 211 245; text=$REPLY     # model name
rgb 138 173 244; cyan=$REPLY     # repo
rgb 198 160 246; magenta=$REPLY  # branch
rgb 166 218 149; ok=$REPLY       # green
rgb 238 212 159; warn=$REPLY     # yellow
rgb 245 169 127; hot=$REPLY      # peach
rgb 237 135 150; bad=$REPLY      # red
rgb 125 196 228; cool=$REPLY     # sapphire
sep=" $dim·$reset "

# pct <value>: REPLY = colored "N%" used, or "--"
pct() {
  local v=${1%.*} c=$ok
  [ -z "$v" ] && { REPLY=--; return; }
  [ "$v" -ge 50 ] && c=$warn
  [ "$v" -ge 80 ] && c=$bad
  REPLY="$c$v%$reset"
}

# left <used>: REPLY = colored "N% left", or "--"
left() {
  local v=${1%.*} c=$ok
  [ -z "$v" ] && { REPLY=--; return; }
  v=$((100 - v)); [ "$v" -lt 0 ] && v=0
  [ "$v" -le 50 ] && c=$warn
  [ "$v" -le 20 ] && c=$bad
  REPLY="$c$v% left$reset"
}

git_part=""
# One git call gives the top level, the common git dir (which names the main
# repository when inside a worktree) and the branch.
if [ -n "$dir" ] && info=$(git -C "$dir" --no-optional-locks rev-parse --path-format=absolute \
  --show-toplevel --git-common-dir --abbrev-ref HEAD 2>/dev/null); then
  { read -r top; read -r common; read -r branch; } <<<"$info"
  common=${common%/}; common=${common%/.git}
  repo=${common##*/}
  [ -z "$repo" ] && repo=${top##*/}
  [ "$branch" = HEAD ] && branch=$(git -C "$dir" --no-optional-locks rev-parse --short HEAD 2>/dev/null)
  git_part="$cyan$repo$reset$dim:$reset$magenta$branch$reset$sep"
elif [ -n "$dir" ] && top=$(git -C "$dir" rev-parse --show-toplevel 2>/dev/null); then
  # No commits yet: HEAD does not resolve, but the branch name is known.
  branch=$(git -C "$dir" --no-optional-locks branch --show-current 2>/dev/null)
  git_part="$cyan${top##*/}$reset$dim:$reset$magenta$branch$reset$sep"
fi

model=${model:-Claude}
case $effort in
  low) ec=$cool ;;
  medium) ec=$ok ;;
  high) ec=$warn ;;
  xhigh) ec=$hot ;;
  max) ec=$'\e[1m'$bad ;;
  *) ec=$dim ;;
esac
model="$text$model$reset"
[ -n "$effort" ] && model="$model $ec$effort$reset"

pct "$ctx"; ctx_s=$REPLY
left "$five"; five_s=$REPLY
left "$week"; week_s=$REPLY
printf '%s%s%s%sctx%s %s%s%s5h%s %s%s%swk%s %s' \
  "$git_part" "$model" "$sep" "$dim" "$reset" "$ctx_s" \
  "$sep" "$dim" "$reset" "$five_s" "$sep" "$dim" "$reset" "$week_s"
