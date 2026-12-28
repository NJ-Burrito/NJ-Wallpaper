#!/bin/bash
# film.sh <out.mp4> : the friends' film (src/pet/brain/friends.rs, film_of_the_friends) over the pond, from the app's own minds and painter
set -e; cd "$(dirname "$0")/../.."; OUT=$1; RAW="$OUT.raw"
NJW_FILM="$RAW" cargo test film_of_the_friends -- --ignored > /dev/null 2>&1
F=assets/fonts/NJSans-Medium.ttf
ffmpeg -v error -y -loop 1 -framerate 30 -i tools/hero/art/pond.webp -f rawvideo -pix_fmt bgra -s 960x540 -r 30 -i "$RAW" -filter_complex "[0]scale=960:540,drawbox=x=0:y=500:w=960:h=40:color=0x06161c:t=fill,drawbox=x=83:y=74:w=48:h=36:color=0xf6c14f:t=fill,drawbox=x=83:y=68:w=22:h=8:color=0xd69e2e:t=fill,drawtext=fontfile=$F:text=Holiday:x=107-tw/2:y=118:fontsize=15:fontcolor=white,drawtext=fontfile=$F:text='10\:24':x=890-tw/2:y=512:fontsize=15:fontcolor=white[b];[1]setpts=PTS-STARTPTS[p];[b][p]overlay=shortest=1:format=auto:alpha=premultiplied" -c:v libx264 -crf 16 -pix_fmt yuv420p "$OUT"
: > "$RAW"   # 3 GB of raw frames: empty it
