# progress.sh: a runner's progress, for the bar a watching terminal draws (sourced by regress.sh, the batteries and
# floor_repeat.sh; read by agents-config's progress.py, its shell-watch band and its `progress` command). A run
# writes ~/.claude/progress/<its pid>.json at each step: how many steps are done of how many, the step it's on and
# when that began, how long that step took the last time and how long the steps left took (the time left is theirs,
# counted down by the reader); each step's time is kept by its name in ~/.claude/progress/times/<label>.tsv for the
# next run's estimate. The file goes as the run ends; one a killed run left names a pid that's gone, and the reader
# drops it.
#   progress_begin <label> [step ...]   the run's steps by name, as far as they're known (a name may repeat)
#   progress_more <step ...>            more of them, found on the way
#   progress_step <step>                the step now starting (the one before it done)
#   progress_beside <n> <step ...>      the steps now running side by side, n at once at the most (told again as one
#                                       begins or ends), and progress_took <step> <seconds>: one of them done
#   progress_end                        the run over (the shell's exit calls it too)
progress_dir=~/.claude/progress
typeset -gA progress_last
typeset -gA progress_now
typeset -ga progress_todo
progress_file=

progress_begin() {
  progress_label=$1; shift
  mkdir -p $progress_dir/times
  progress_file=$progress_dir/$$.json
  progress_times=$progress_dir/times/${progress_label// /_}.tsv
  progress_last=(); progress_todo=("$@"); progress_total=$#; progress_done=0; progress_name=; progress_now=(); progress_lanes=1
  progress_started=$(date +%s); progress_step_at=$progress_started
  local n s
  [[ -f $progress_times ]] && while IFS=$'\t' read -r n s; do [[ -n $n ]] && progress_last[$n]=$s; done < $progress_times
  progress_write
}

progress_more() {
  [[ -n $progress_file ]] || return 0
  progress_todo+=("$@"); (( progress_total += $# ))
  progress_write
}

# The step that was running done: its time kept for the next run's estimate
progress_close() {
  progress_now=(); progress_lanes=1
  [[ -n $progress_name ]] || return 0
  progress_keep $progress_name $(( $(date +%s) - progress_step_at ))
  progress_name=
}

progress_keep() {
  progress_last[$1]=$2
  (( progress_done += 1 ))
  local n
  for n in ${(ko)progress_last}; do print -r -- "$n"$'\t'"$progress_last[$n]"; done > $progress_times.tmp && mv -f $progress_times.tmp $progress_times
}

progress_step() {
  [[ -n $progress_file ]] || return 0
  progress_close
  progress_name=$1; progress_step_at=$(date +%s)
  progress_off $1
  progress_write
}

# A step off the steps to come; one that wasn't among them is one more
progress_off() {
  local i=${progress_todo[(ie)$1]}
  if (( i <= $#progress_todo )); then progress_todo[i]=(); else (( progress_total += 1 )); fi
}

progress_beside() {
  [[ -n $progress_file ]] || return 0
  progress_lanes=$1; shift
  local n
  for n in "$@"; do
    [[ -n $progress_now[$n] ]] || { progress_off $n; progress_now[$n]=$(date +%s) }
  done
  progress_write
}

progress_took() {
  [[ -n $progress_file ]] || return 0
  unset "progress_now[$1]"
  progress_keep $1 $2
}

# The file written whole and moved into place (a reader never sees half of one). A step never timed before counts as
# the mean of those that were; with none timed (known 0) the reader gives no time left
progress_write() {
  local n sum=0 known=0 mean=0 rest=0 usual=0 left now
  for n in ${(k)progress_last}; do (( sum += progress_last[$n], known += 1 )); done
  (( known )) && mean=$(( sum / known ))
  for n in $progress_todo; do (( rest += ${progress_last[$n]:-$mean} )); done
  [[ -n $progress_name ]] && usual=${progress_last[$progress_name]:-$mean}
  # (side by side: as if one step were running, as long as the longest left of them; those to come at that many at once)
  if (( $#progress_now )); then
    now=$(date +%s); progress_step_at=$now
    for n in ${(k)progress_now}; do
      left=$(( ${progress_last[$n]:-$mean} - (now - progress_now[$n]) ))
      (( left > usual )) && usual=$left
    done
    rest=$(( rest / progress_lanes ))
  fi
  print -r -- "{\"label\":\"$progress_label\",\"pid\":$$,\"done\":$progress_done,\"total\":$progress_total,\"current\":\"${progress_name:-${(kj:, :)progress_now}}\",\"started\":$progress_started,\"step_started\":$progress_step_at,\"usual\":$usual,\"rest\":$rest,\"known\":$known}" > $progress_file.tmp && mv -f $progress_file.tmp $progress_file
}

progress_end() {
  [[ -n $progress_file ]] || return 0
  progress_close
  rm -f $progress_file $progress_file.tmp
  progress_file=
}
trap progress_end EXIT
