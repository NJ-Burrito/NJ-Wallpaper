#!/bin/bash
# go.sh file.py ... : run the files in the open Blender on the PC, in name order, and print their logs
cd "$(dirname "$0")"; P=O:/Burrito/projects/NJ-Wallpaper-pets
scp -q "$@" deskb:$P/up/ && ssh deskb "move /y O:\\Burrito\\projects\\NJ-Wallpaper-pets\\up\\*.py O:\\Burrito\\projects\\NJ-Wallpaper-pets\\inbox\\ >nul" || exit 1
ssh deskb "powershell -NoProfile -Command \"\$i='$P/inbox'; for(\$k=0;\$k -lt 700;\$k++){ if(-not (Get-ChildItem \$i -Filter *.py)){break}; Start-Sleep -Milliseconds 400 }; Get-ChildItem \$i -Filter *.log | Sort-Object Name | % { '== '+\$_.Name; Get-Content \$_.FullName -Tail 15 }; Get-ChildItem \$i | Move-Item -Destination '$P/out' -Force\""
