//! The command model. Help text here is the CLI's only command inventory.

use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};

const ROOT_AFTER: &str = "\
Typical flow:
  1. pptdif inspect deck.pptx                 slides, layouts, counts (no text)
  2. pptdif compare old.pptx new.pptx         what changed, slides aligned
  3. pptdif compare old.pptx new.pptx --slide 4 --kind text --format text
  4. pptdif text new.pptx --slide 4 --format text

Output:
  Commands print one JSON object to stdout: {ok, command, result, warnings,
  error, metadata}. Exit status 0 = ok, 1 = failure, 2 = invalid invocation.
  Views accept --format text for a compact listing; failures stay JSON.
  --pretty indents JSON. Help and --version are plain text.

Updates:
  A JSON compare looks once a day for a newer pptdif release and, when
  there is one, adds an advisories list to the envelope; it never changes
  the result or exit status. pptdif version --check looks on request.
  PPTDIF_NO_UPDATE_CHECK=1 turns checks off.
  pptdif upgrade installs the latest release over a release archive's
  pptdif.exe; pptdif never updates itself otherwise.

pptdif reads .pptx and .pptm files (and their template and show variants)
as saved; it needs no PowerPoint. The not_compared warning of inspect and
text names what they do not show: embedded objects, media, ink, animations,
custom shows, and macros. compare lists those where they differ, and carries
the warning only for a file inside a deck that it cannot read.";

#[derive(Debug, Parser)]
#[command(
    name = "pptdif",
    bin_name = "pptdif",
    version,
    about = "Compare PowerPoint presentations: slides, text, shapes, and formatting.",
    after_help = ROOT_AFTER
)]
pub struct Cli {
    /// Indent JSON output.
    #[arg(long, global = true)]
    pub pretty: bool,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Format {
    Json,
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CompareFormat {
    Json,
    Text,
    /// A self-contained side-by-side report; needs -o.
    Html,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Kind {
    Deck,
    Slide,
    Shape,
    Text,
    Notes,
    Geometry,
    Format,
    Table,
    Picture,
    Chart,
    Comment,
    Section,
    Layout,
    Master,
    Theme,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Align {
    /// Pair slides by their titles and text.
    Content,
    /// Pair slide n with slide n.
    Position,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Presentation structure without slide text: the slide size, each
    /// slide's id, visibility, layout, section, and counts of shapes,
    /// groups, placeholders, pictures, tables, charts, notes, and comments,
    /// plus sections and the masters with their layouts.
    #[command(after_help = "\
Examples:
  pptdif inspect deck.pptx
  pptdif inspect deck.pptx --format text

A slide's id (sldId) is stable while the slide stays in one file; index is
its position in the show. shapes counts every shape except groups, group
members included.")]
    Inspect {
        /// The presentation (.pptx or .pptm).
        deck: PathBuf,
        #[arg(long, value_enum, default_value_t = Format::Json)]
        format: Format,
    },
    /// The text of every shape, slide by slide, with each paragraph's
    /// outline level, and the speaker notes.
    #[command(after_help = "\
Examples:
  pptdif text deck.pptx
  pptdif text deck.pptx --slide 3 --format text

Fields (slide numbers, dates) show the text PowerPoint saved; line breaks
inside a paragraph are \\n. hidden marks a slide that the show leaves out.")]
    Text {
        /// The presentation (.pptx or .pptm).
        deck: PathBuf,
        /// Only this slide (1-based position).
        #[arg(long)]
        slide: Option<usize>,
        #[arg(long, value_enum, default_value_t = Format::Json)]
        format: Format,
    },
    /// What changed between two presentations. Slides pair by title and
    /// text, so an inserted or reordered slide is one change; shapes pair
    /// within each slide by placeholder, id, name, and content; paragraphs
    /// align, so a new bullet is one change.
    #[command(after_help = "\
Examples:
  pptdif compare v1.pptx v2.pptx
  pptdif compare v1.pptx v2.pptx --kind text,notes --format text
  pptdif compare v1.pptx v2.pptx --slide 4 --limit 0
  pptdif compare v1.pptx v2.pptx --format html -o report.html
  pptdif compare v1.pptx v2.pptx --format html -o report.html --no-images

Reading the result:
  slides lists slide pairs (id p<n>) with a status: same, changed, onlyBase,
  onlyOther, or moved (a moved slide may also carry edits). Each change has a
  stable id, a kind, a status (changed, onlyBase, onlyOther, moved), and
  base and other sides naming the slide (1-based), the shape (id, name,
  placeholder), the paragraph or table row and column (1-based), and its
  text. Kinds: slide (added, removed, moved, visibility, layout,
  background, transition, animations), shape (added, removed, kind, name,
  zOrder, group, alternative text, links, embedded files), text and notes
  (paragraphs, and the links on them), geometry (x, y, width, height in
  points, rotation, flips, a table's column widths and row heights; beyond
  --tolerance), format (run and paragraph formatting of unchanged text, a
  shape's outline, fill, line, effects, style, and text box, a cell's fill,
  borders, and margins, how a chart looks), table (rows, columns, cells, the table's style,
  style options, and background), picture (image content, crop,
  recolouring), chart (kinds, titles, series, categories, and values as
  last drawn, axes, legend, data labels, and the workbook behind it),
  comment (text, author, replies, resolved), and, under objects,
  deck (slide size, custom shows, embedded fonts, macros), section, layout
  and master (shapes, background, text styles), and theme (fonts, colours,
  line, fill, and effect styles). Whatever else differs is listed under the
  name the file has for it, as a path. Changed properties are listed with
  both values. summary counts everything; listed and omitted say what
  --kind, --slide, and --limit left out. Fields compare by kind, not by the
  number or date they showed, so renumbered footers are not changes.
  Formatting and geometry show the values in effect (inherited through the
  layout, master, and theme), and are reported on a slide only where the
  slide itself writes something different; a change to a layout, master,
  or theme is reported once, under objects.")]
    Compare {
        /// The earlier presentation (left side).
        base: PathBuf,
        /// The later presentation (right side).
        other: PathBuf,
        /// Only slide pairs with this slide (1-based) on either side.
        #[arg(long)]
        slide: Option<usize>,
        /// Only these kinds of change.
        #[arg(long, value_enum, value_delimiter = ',')]
        kind: Vec<Kind>,
        /// The most changes to list; 0 lists every change.
        #[arg(long, default_value_t = 500)]
        limit: usize,
        /// Also list slides with no changes.
        #[arg(long)]
        all: bool,
        /// Positions and sizes closer than this, in points, are equal.
        #[arg(long, default_value_t = 0.5)]
        tolerance: f64,
        #[arg(long, value_enum, default_value_t = Align::Content)]
        align: Align,
        #[arg(long, value_enum, default_value_t = CompareFormat::Json)]
        format: CompareFormat,
        /// Write the result to this file (required for html), in a folder
        /// that exists; stdout then carries a summary envelope.
        #[arg(short = 'o', long)]
        output: Option<PathBuf>,
        /// Replace an existing output file (never a compared deck).
        #[arg(long)]
        force: bool,
        /// The HTML report's default, kept for scripts written when slide
        /// images were opt-in.
        #[arg(long, hide = true)]
        images: bool,
        /// In the HTML report, draw slides schematically instead of having
        /// PowerPoint render the changed ones (Windows with PowerPoint only,
        /// about a minute; without it the report is schematic, with a
        /// warning).
        #[arg(long, conflicts_with = "images")]
        no_images: bool,
    },
    /// This pptdif's version and release target; with --check, also how it
    /// compares with the latest published release.
    #[command(after_help = "Examples:
  pptdif version
  pptdif version --check

--check asks GitHub for the latest release and reports, under releaseCheck,
how this version compares with it. Without an answer it goes by the last one
and says how old that is; problems are part of the result, not a failure.
A compare that prints JSON asks too, at most once a day (an hour after a
failed request) and for at most 1.5 seconds, and adds an update_available
advisory when a newer release is known. The request says nothing about
decks. The answer is kept in the user cache directory (PPTDIF_CACHE_DIR
moves it). PPTDIF_NO_UPDATE_CHECK=1 turns every check off, this one included.
installation says how this pptdif was installed: release_archive (pptdif
upgrade updates it) or source (cargo install updates it).")]
    Version {
        /// Compare with the latest published release.
        #[arg(long)]
        check: bool,
    },
    /// Replace this pptdif.exe with the latest release.
    #[command(after_help = "Examples:
  pptdif upgrade --check
  pptdif upgrade

Only an executable from a release archive upgrades itself; one built from
source (cargo install) fails with unmanaged_installation and names the cargo
command that updates it. upgrade asks GitHub for the latest release, downloads this
platform's archive, checks it against the release's SHA-256, runs the new
executable to confirm its version, and swaps it in beside the running one,
which stays as .pptdif-old-<pid>.exe until the next upgrade removes it.
result.status is up_to_date, ahead, update_available or
incomplete_distribution (with --check), or upgraded. --check downloads no
archive. PPTDIF_NO_UPDATE_CHECK does not apply: upgrade is always explicit.")]
    Upgrade {
        /// Report what an upgrade would do without downloading or changing
        /// anything.
        #[arg(long)]
        check: bool,
    },
}

impl Command {
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Inspect { .. } => "inspect",
            Self::Text { .. } => "text",
            Self::Compare { .. } => "compare",
            Self::Version { .. } => "version",
            Self::Upgrade { .. } => "upgrade",
        }
    }
}
