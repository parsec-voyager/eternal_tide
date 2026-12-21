#!/usr/bin/env zsh
# Tests tools/git-hooks/pre-push on throwaway repos (an origin and a clone, the hook installed by core.hooksPath), in
# a second or two: what a push passes and what it's refused for. Run it after editing the hook. Prints a line per
# check, and exits 1 if any failed.
here=${0:A:h}
tmp=$(mktemp -d)
trap 'rm -rf $tmp' EXIT
integer failed=0
check() {  # name, the push's expected outcome (pass/refused), the push command's output, its exit status
  local got=pass
  (( $4 )) && got=refused
  if [[ $got == $2 ]]; then print -r -- "ok    $1"; else print -r -- "FAIL  $1: $got ($3)"; failed+=1; fi
}
today=$(date +%F)
pd=ProtonDrive  # (put together here, so this file holds no folder's full name itself)
old=$(date -v-5d +%F 2>/dev/null || date -d '5 days ago' +%F)
integer edits=0
todo() {  # the date of the item above the code-review item (each call a change to the file)
  edits+=1
  print -r -- "## 1. Land what's in flight

### [~] A bug

Last checked: $1, abc1234: present (check $edits).

### [ ] The code reviews of last week

## 2. Later" > TODO.md
}
setup() {  # a fresh origin and clone at $tmp/$1, with or without a TODO.md
  git init -q --bare $tmp/$1.git
  git clone -q $tmp/$1.git $tmp/$1 2>/dev/null
  cd $tmp/$1
  git config user.name t; git config user.email t@t; git config core.hooksPath $here
  [[ $2 == todo ]] && todo $today
  print one > a.txt; git add -A; git commit -qm one; git push -q origin HEAD:main 2>/dev/null
  git branch -q -u origin/main
}
push() { out=$(env $@ git push -q origin HEAD:main 2>&1); rc=$? }

setup game todo
print two >> a.txt; todo $today; git commit -qam two; push
check "a push changing TODO.md, every item current, passes" pass "$out" $rc
print three >> a.txt; git commit -qam three; push
check "a push not changing TODO.md is refused" refused "$out" $rc
[[ $out == *"changes TODO.md"* ]] || { print "FAIL  ... saying why: $out"; failed+=1 }
push TODO_CHECKED=1
check "TODO_CHECKED=1 lets it through" pass "$out" $rc
todo $old; git commit -qam stale; push
check "an item last checked 5 days ago is refused" refused "$out" $rc
[[ $out == *"A bug: last checked $old"* ]] || { print "FAIL  ... naming the item: $out"; failed+=1 }
todo $today; git commit -qam fresh; push
check "rechecked, it passes" pass "$out" $rc

print "path = \"~/Library/CloudStorage/$pd-someone@example.org-folder/x\"" > b.txt; git add b.txt
todo $today; git commit -qm leak
print "path = \"~/Library/CloudStorage/$pd-*-folder/x\"" > b.txt; git commit -qam "found by pattern"; push
check "a cloud folder's full name, taken out again in the same push, is refused" refused "$out" $rc
[[ $out == *"$pd-someone"* ]] || { print "FAIL  ... showing the line: $out"; failed+=1 }
push PRIVATE_CHECKED=1
check "PRIVATE_CHECKED=1 lets it through" pass "$out" $rc
print 'secret@example\.org' > .git/info/private_patterns
print 'mail = "Secret@Example.org"' > c.txt; git add c.txt; todo $today; git commit -qm mail; push
check "a pattern of .git/info/private_patterns, case ignored, is refused" refused "$out" $rc
git reset -q --hard HEAD~1
print 'key = "AIza'${(l:35::x:)}'"' > c.txt; git add c.txt; todo $today; git commit -qm key; push
check "a Google API key is refused" refused "$out" $rc
git reset -q --hard HEAD~1

setup addon
print 'two' >> a.txt; git commit -qam two; push
check "a repo without TODO.md: a clean push passes" pass "$out" $rc
print "p = \"$pd-someone@example.org-folder\"" >> a.txt; git commit -qam leak; push
check "a repo without TODO.md: a private detail is refused" refused "$out" $rc

(( failed )) && { print "$failed failed"; exit 1 }
print "all passed"
