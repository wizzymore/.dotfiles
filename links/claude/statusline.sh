#!/usr/bin/env bash
# Claude Code status line: repo:branch | model | ctx % used | 5h % left | week % left
input=$(cat)

j() { jq -r "$1 // empty" <<<"$input" 2>/dev/null; }

dir=$(j '.workspace.current_dir')
[ -z "$dir" ] && dir=$(j '.cwd')
model=$(j '.model.display_name')
ctx=$(j '.context_window.used_percentage')
five=$(j '.rate_limits.five_hour.used_percentage')
week=$(j '.rate_limits.seven_day.used_percentage')

dim=$'\e[2m'; reset=$'\e[0m'; cyan=$'\e[36m'; magenta=$'\e[35m'

pct() {
  local v=${1%.*}
  [ -z "$v" ] && { printf -- '--'; return; }
  local c=$'\e[32m'
  [ "$v" -ge 50 ] && c=$'\e[33m'
  [ "$v" -ge 80 ] && c=$'\e[31m'
  printf '%s%s%%%s' "$c" "$v" "$reset"
}

left() {
  local v=${1%.*}
  [ -z "$v" ] && { printf -- '--'; return; }
  v=$((100 - v)); [ "$v" -lt 0 ] && v=0
  local c=$'\e[32m'
  [ "$v" -le 50 ] && c=$'\e[33m'
  [ "$v" -le 20 ] && c=$'\e[31m'
  printf '%s%s%% left%s' "$c" "$v" "$reset"
}

git_part=""
if [ -n "$dir" ] && top=$(git -C "$dir" rev-parse --show-toplevel 2>/dev/null); then
  repo=$(basename "$(git -C "$dir" rev-parse --path-format=absolute --git-common-dir 2>/dev/null | sed 's#/\.git$##')")
  [ -z "$repo" ] && repo=$(basename "$top")
  branch=$(git -C "$dir" --no-optional-locks branch --show-current 2>/dev/null)
  [ -z "$branch" ] && branch=$(git -C "$dir" --no-optional-locks rev-parse --short HEAD 2>/dev/null)
  git_part="${cyan}${repo}${reset}${dim}:${reset}${magenta}${branch}${reset} ${dim}|${reset} "
fi

printf '%s%s %s|%s ctx %s %s|%s 5h %s %s|%s wk %s' \
  "$git_part" "${model:-Claude}" "$dim" "$reset" "$(pct "$ctx")" \
  "$dim" "$reset" "$(left "$five")" "$dim" "$reset" "$(left "$week")"
