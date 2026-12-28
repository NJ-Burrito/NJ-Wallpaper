#!/bin/bash
# bg.sh <pet> file.py ... : runs the files (in this order) in a windowless Blender on the PC, in the pet's own work folder, and prints what they said
PET=$1; shift; cd "$(dirname "$0")"; W="O:\\Burrito\\projects\\NJ-Wallpaper-pets\\$PET"; U=O:/Burrito/projects/NJ-Wallpaper-pets/$PET
ssh deskb "if not exist $W\\up mkdir $W\\up & if not exist $W\\out\\sheet mkdir $W\\out\\sheet"; scp -q bg.py deskb:$U/ && scp -q "$@" deskb:$U/up/ || exit 1
N=(); for f in "$@"; do N+=("$(basename "$f")"); done
ssh deskb "O:\\Apps\\blender-5.3.1-windows-x64\\blender.exe -b --factory-startup -P $W\\bg.py -- $W ${N[*]}" 2>&1 | grep -vE "^(Fra:|Saved:|Time:|Blender |$)|Remaining|Sample |^[0-9][0-9]:[0-9]|OBJ import"
