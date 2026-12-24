#!/bin/sh
# A stand-in for PowerShell, for the tests of what goes on around its scripts.
# What to do in place of each is in the files `export` and `close` beside the
# scratch folder, and which it was given goes into `asked`.
here=$(dirname "$PPTDIF_STATE")/..
case "$6" in *Open-Copy*) script=export ;; *) script=close ;; esac
echo $script >> "$here/asked"
. "$here/$script"
