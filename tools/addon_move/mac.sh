#!/bin/zsh
# The Mac's part of the add-on's move (README.md beside this file). Each prints what it did, and stops at the first
# thing that isn't as it should be. Nothing is deleted: the old checkout is renamed.
#
#     mac.sh look        what's only in the old checkout: changes, files git doesn't track, stashes, commits not on
#                        GitHub, worktrees. Reads, changes nothing.
#     mac.sh swap        once the move is merged and pulled: the files git doesn't track taken along, the old checkout
#                        kept as eternal_tide_blender_before_the_move, and in its place a folder of links into
#                        eternal_tide/blender, so the map build scripts, aliases and notes that name it go on working.
#     mac.sh undo        swap taken back
#     mac.sh key         once the engine's names are merged and pulled: the Google key's folder by its new name, a link
#                        by its old one, and Godot's list of extensions
#     mac.sh settings    once the add-on's names are merged and pulled: the renamed add-on installed in place of the old
#                        one, with the preferences it had. No Blender may be open.
#
# WORKSPACES, BLENDER, BLENDER_USER_RESOURCES (environment): other places than the Mac's own, to try it.
set -eu
setopt extended_glob null_glob
here=${0:A:h}
workspaces=${WORKSPACES:-~/workspaces}
blender=${BLENDER:-/Applications/Blender.app/Contents/MacOS/Blender}
old=$workspaces/eternal_tide_blender
kept=$workspaces/eternal_tide_blender_before_the_move
new=$workspaces/eternal_tide/blender
stop() { print -u2 -r -- "mac.sh: $*"; exit 1 }

# The files git ignores that are worth taking: not the wheels (fetched again), caches, builds or backups
ignored() {
  git -C $1 ls-files --others --ignored --exclude-standard |
    grep -vE '(^|/)(__pycache__|venv|dist)/|\.(whl|zip|blend1|pyc)$|(^|/)\.DS_Store$' || true
}

look() {
  local found=0 repo=${1:-$old} lines
  [[ -d $repo/.git ]] || stop "$repo isn't a checkout (swapped already?)"
  git -C $repo fetch --quiet origin
  say() { [[ -z $2 ]] || { print -r -- "$1:"; print -r -- "$2" | sed 's/^/  /'; found=1 } }
  say "changes not committed, and files git doesn't know" "$(git -C $repo status --porcelain)"
  say "stashes" "$(git -C $repo stash list)"
  say "commits on no branch of GitHub's" "$(git -C $repo log --oneline --branches HEAD --not --remotes)"
  say "other worktrees" "$(git -C $repo worktree list | tail -n +2)"
  (( found )) || print "look: nothing in $repo that isn't on GitHub"
  lines=$(ignored $repo)
  [[ -z $lines ]] || { print "ignored by git, which swap takes along:"; print -r -- "$lines" | sed 's/^/  /' }
  return $found
}

links() {  # the folder of links in the old checkout's place, the add-on's folder by its old name whatever it's now
  mkdir -p $old
  local entry
  for entry in $old/*(@); do rm $entry; done
  for entry in $new/*; do ln -s $entry $old/${entry:t}; done
  [[ -e $old/eternal_return ]] || ln -s $new/eternal_tide $old/eternal_return
}

renamed() {  # what git doesn't track stayed in the add-on's folder of the old name when the pull renamed it
  local file
  if [[ -d $new/eternal_return ]]; then
    for file in $new/eternal_return/**/*(.D); do
      file=${file#$new/eternal_return/}
      [[ $file != *.whl && $file != *.pyc && ${file:t} != .DS_Store && ! -e $new/eternal_tide/$file ]] || continue
      mkdir -p $new/eternal_tide/${file:h}
      mv $new/eternal_return/$file $new/eternal_tide/$file
      print -r -- "taken along: $file"
    done
    mkdir -p $kept
    mv $new/eternal_return $kept/eternal_return.left-by-the-rename
  fi
  [[ ! -d $old || -d $old/.git ]] || links
}

swap() {
  [[ -f $new/AGENTS.md ]] || stop "no $new: pull main first"
  [[ ! -e $kept ]] || stop "$kept is there already"
  look || stop "commit, push or put away what's listed first"
  local file
  ignored $old | while read -r file; do
    [[ ! -e $new/$file ]] || continue
    mkdir -p $new/${file:h}
    cp -p $old/$file $new/$file
    print -r -- "taken along: $file"
  done
  mv $old $kept
  links
  print "swap: $old is links into $new; the old checkout is $kept"
}

undo() {
  [[ -d $kept/.git && ! -d $old/.git ]] || stop "nothing to take back"
  local entry
  for entry in $old/*(N); do [[ -L $entry ]] || stop "$entry isn't a link: look at it first"; done
  rm $old/*(@) && rmdir $old && mv $kept $old
  print "undo: $old is the old checkout again"
}

key() {
  local before=${XDG_CONFIG_HOME:-~/.config}/eternal_return after=${XDG_CONFIG_HOME:-~/.config}/eternal_tide
  [[ -f $workspaces/eternal_tide/godot/eternal_tide.gdextension ]] ||
    stop "the engine's names aren't in yet: pull main first"
  if [[ -d $before && ! -L $before ]]; then
    [[ ! -e $after ]] || stop "both $before and $after are there: look at them first"
    mv $before $after && ln -s $after $before
    print "key: $after, with a link by the old name"
  fi
  local list=$workspaces/eternal_tide/godot/.godot/extension_list.cfg
  if [[ -f $list ]] && grep -q eternal_return $list; then
    sed 's/eternal_return\.gdextension/eternal_tide.gdextension/' $list > $list.new && mv $list.new $list
    print "key: Godot's list of extensions has the new name"
  fi
  print "key: now build the extension again (its file has a new name too), for the Mac and the headset"
}

settings() {
  [[ -f $new/eternal_tide/blender_manifest.toml ]] || stop "the add-on's names aren't in yet: pull main first"
  ! pgrep -x ${blender:t} > /dev/null || stop "a Blender is open: close it first"
  local resources=${BLENDER_USER_RESOURCES:-~/Library/Application Support/Blender/5.2}
  local folder="$resources/before-eternal-tide" file back=""
  file="$folder/settings.json"
  [[ ! -e $folder ]] || stop "$folder is there from before: look at it first"
  renamed
  mkdir -p $folder
  cp "$resources/config/userpref.blend" $folder/
  try() {  # Blender's own word on it, not its exit status alone (a command's is 0 whatever happened)
    local want=$1 out; shift
    out=$($blender -b "$@" 2>&1) && grep -q -- $want <<< $out && grep -- $want <<< $out && return
    print -u2 -r -- "$out"; stop "stopped; the preferences as they were: $folder/userpref.blend$back"
  }
  try "SETTINGS ok" --python-exit-code 1 --python $here/settings.py -- save $file
  $new/tools/fetch_wheels.sh
  try "created:" --factory-startup --command extension build --source-dir $new/eternal_tide \
    --output-filepath $folder/eternal_tide.zip
  # (from here on the old one is gone: Blender would register both, over each other)
  back="; to go back: that file into $resources/config, then $kept/eternal_return/install.sh"
  try "STATUS Removed" --command extension remove eternal_return
  try "STATUS Installed" --command extension install-file -r user_default --enable $folder/eternal_tide.zip
  try "SETTINGS ok" --python-exit-code 1 --python $here/settings.py -- load $file
  # (read again by a Blender of its own: what was saved, not what was set)
  try "SETTINGS ok" --python-exit-code 1 --python $here/settings.py -- check $file
  print "settings: the renamed add-on is installed with the old one's preferences; what was there before is in $folder"
}

case ${1:-} in
  look|swap|undo|key|settings) $1;;
  *) sed -n '2,/^set -eu/p' $0 | sed '$d; s/^# \{0,1\}//'; exit 2;;
esac
