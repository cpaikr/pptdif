#!/bin/zsh
# list.sh EXE KEY FROM TO [WIDTH]: the text listing of one step, cut to WIDTH.
cd "${0:h}"; PPTDIF_NO_UPDATE_CHECK=1 "$1" compare "decks/$2/$3.pptx" "decks/$2/$4.pptx" --format text --limit 0 | cut -c1-${5:-260}
