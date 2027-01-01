#!/bin/zsh
src=${0:A:h}
out=${src:h}/eternal_tide.zip
bb=/Applications/Blender.app/Contents/MacOS/Blender

# The add-on by its id of before January 2027 is another add-on to Blender: with both on, each registers over the other
old=${BLENDER_USER_RESOURCES:-~/Library/Application\ Support/Blender/5.2}/extensions/user_default/eternal_return
if [[ -e $old ]]; then
  print -u2 "An Eternal Tide from before January 2027 is installed: $old"
  print -u2 "Blender would run both. Remove it first (Edit > Preferences > Get Extensions; its preferences go with it)."
  exit 1
fi

# The wheels the manifest lists, fetched if they aren't here (they aren't kept in git: tools/fetch_wheels.sh); --enable
# also installs them: a reinstall without it leaves out wheels new since the last install
${src:h}/tools/fetch_wheels.sh && \
$bb -b --factory-startup --command extension build --source-dir $src --output-filepath $out && \
$bb -b --command extension install-file -r user_default --enable $out
