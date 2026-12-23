#!/bin/sh
# Only mounted inside the isolated Google sign-in process.
umask 077
printf '%s' "$1" > /profile/link.tmp && mv /profile/link.tmp /profile/link
