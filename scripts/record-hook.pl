#!/usr/bin/perl
# Used as a hook command while recording. Saves each event as it came, with the
# time and what tells kinds of sessions apart. Prints nothing.
# DECKHAND_RECORD names the folder. Raw recordings are private: keep them out of
# the repo, and run clean-recording.mjs on them.
use strict;
use warnings;
use Time::HiRes qw(clock_gettime CLOCK_REALTIME);

my $at = sprintf "%.0f", clock_gettime(CLOCK_REALTIME) * 1e6;
my $folder = $ENV{DECKHAND_RECORD} or exit 0;
my $entry = $ENV{CLAUDE_CODE_ENTRYPOINT} // "";
$entry =~ s/[^\w-]//g;
local $/;
my $input = <STDIN>;
open my $file, ">", "$folder/$at-$$.json" or exit 0;
print $file qq({"at_us":$at,"parent":@{[getppid]},"entrypoint":"$entry","input":$input});
close $file;
exit 0;
