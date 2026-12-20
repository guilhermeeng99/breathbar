#!/usr/bin/perl
# SPEC-0021 §3.4: CHANGELOG.md edits for scripts/release.sh. Rewrites the file
# in place; never touches anything but the Unreleased section, the new section
# and (fold) the folded rc sections.
# Usage: changelog.pl FILE NEW DATE move           Unreleased entries → ## [NEW] - DATE
#        changelog.pl FILE NEW DATE nochange PREV  ## [NEW] holds "- No changes since PREV."
#        changelog.pl FILE NEW DATE fold [BASE]    Unreleased + every ## [NEW-rc.*] and
#                                                  ## [BASE-rc.*] → ## [NEW] (BASE: the current
#                                                  rc line, never published)
#        changelog.pl FILE - - unreleased-empty    exit 0 if Unreleased has no entry
use strict;
use warnings;

my ($file, $new, $date, $mode, $prev) = @ARGV;
die "usage: changelog.pl FILE NEW DATE move|nochange PREV|fold [BASE]|unreleased-empty\n" unless defined $mode;
open(my $in, '<', $file) or die "cannot read $file: $!\n";
my @lines = <$in>;
close($in);
chomp @lines;

# Split into a preamble and sections that start at "## ".
my @pre;
my @sections;    # each: { head => "## …", body => [lines] }
for my $l (@lines) {
  if ($l =~ /^## /) { push @sections, { head => $l, body => [] }; }
  elsif (@sections) { push @{ $sections[-1]{body} }, $l; }
  else { push @pre, $l; }
}
my ($u) = grep { $sections[$_]{head} eq '## [Unreleased]' } 0 .. $#sections;
die "$file has no '## [Unreleased]' section\n" unless defined $u;

sub trim_block {    # drop leading and trailing blank lines
  my @b = @_;
  shift @b while @b && $b[0] !~ /\S/;
  pop @b while @b && $b[-1] !~ /\S/;
  return @b;
}
sub has_entries { return scalar grep { /\S/ && !/^### / } @_; }

my @ubody = trim_block(@{ $sections[$u]{body} });
if ($mode eq 'unreleased-empty') { exit(has_entries(@ubody) ? 1 : 0); }

my @newbody;
my @drop;    # indexes of sections removed (fold)
if ($mode eq 'move') {
  die "the Unreleased section is empty\n" unless has_entries(@ubody);
  @newbody = @ubody;
} elsif ($mode eq 'nochange') {
  die "nochange needs PREV\n" unless defined $prev;
  @newbody = has_entries(@ubody) ? @ubody : ("- No changes since $prev.");
} elsif ($mode eq 'fold') {
  # Newest first: Unreleased, then rc sections, newest version first.
  my @bases = grep { defined && $_ ne '' } ($new, $prev);
  my $rc_re = join('|', map { quotemeta } @bases);
  my $rc_key = sub {
    my ($a1, $b1, $c1, $n) = $_[0] =~ /^## \[(\d+)\.(\d+)\.(\d+)-rc\.(\d+)\]/;
    return sprintf('%010d%010d%010d%010d', $a1, $b1, $c1, $n);
  };
  my @rc = grep { $sections[$_]{head} =~ /^## \[(?:$rc_re)-rc\.\d+\]/ } 0 .. $#sections;
  @rc = sort { $rc_key->($sections[$b]{head}) cmp $rc_key->($sections[$a]{head}) } @rc;
  @drop = @rc;
  my (@order, %groups);
  for my $body ([@ubody], map { [ @{ $sections[$_]{body} } ] } @rc) {
    my $g = '';
    for my $l (@$body) {
      if ($l =~ /^### (.*)$/) { $g = $1; next; }
      next if $l =~ /^- No changes since /;
      push @order, $g unless exists $groups{$g};
      push @{ $groups{$g} }, $l;
    }
  }
  for my $g (@order) {
    my @b = grep { /\S/ } @{ $groups{$g} };    # entries are contiguous list items
    next unless @b;
    push @newbody, '' if @newbody;
    push @newbody, "### $g" if $g ne '';
    push @newbody, @b;
  }
  die "folding Unreleased and the rc sections gives no entries\n" unless has_entries(@newbody);
} else {
  die "unknown mode '$mode'\n";
}

# Write: preamble, empty Unreleased, the new section, then the remaining sections.
my %dropped = map { $_ => 1 } @drop;
my @out = (@pre);
for my $i (0 .. $#sections) {
  next if $dropped{$i};
  if ($i == $u) {
    push @out, '## [Unreleased]', '', "## [$new] - $date", '', @newbody, '';
    next;
  }
  push @out, $sections[$i]{head}, @{ $sections[$i]{body} };
}
pop @out while @out && $out[-1] !~ /\S/;
open(my $fh, '>', $file) or die "cannot write $file: $!\n";
print $fh join("\n", @out), "\n";
close($fh);
