//! Says which attributes of a graph have no effect here.

use super::notes::Notes;
use super::syntax::Text;

/// Attributes that the layout or the painter reads, and those that only steer other programs or hosts.
const KNOWN: &str = "Damping K URL _draw_ _gradient_ _hdraw_ _hldraw_ _ldraw_ _tdraw_ _tldraw_ area arrowhead arrowsize \
    arrowtail bb beautify bgcolor center charset class cluster clusterrank color colorscheme comment compound \
    concentrate constraint decorate defaultdist dim dimen dir diredgeconstraints distortion dpi edgeURL edgehref \
    edgetarget edgetooltip epsilon esep fillcolor fixedsize fontcolor fontname fontnames fontpath fontsize \
    forcelabels gradientangle group headURL head_lp headclip headhref headlabel headport headtarget headtooltip \
    height href id image imagepath imagepos imagescale inputscale key label labelURL label_scheme labelangle \
    labeldistance labelfloat labelfontcolor labelfontname labelfontsize labelhref labeljust labelloc labeltarget \
    labeltooltip landscape layer layerlistsep layers layerselect layersep layout len levels levelsgap lhead \
    lheight linelength lp ltail lwidth margin maxiter mclimit mindist minlen mode model newrank nodesep nojustify \
    normalize notranslate nslimit nslimit1 oneblock ordering orientation outputorder overlap overlap_scaling \
    overlap_shrink pack packmode pad page pagedir pencolor penwidth peripheries pin pos quadtree quantum radius \
    rank rankdir ranksep ratio rects regular remincross repulsiveforce resolution root rotate rotation samehead \
    sametail samplepoints searchsize sep shape showboxes sides size skew smoothing sortv splines start style \
    stylesheet tailURL tail_lp tailclip tailhref taillabel tailport tailtarget tailtooltip target tooltip \
    truecolor vertices viewport voro_margin weight width xdotversion xlabel xlp z TBbalance";

/// Attributes that would change the drawing but are left out.
const MISSING: &str = "_background labelaligned shapefile";

pub(super) fn note_attribute(name: &str, value: &Text, notes: &Notes) {
    let lists = |names: &str| names.split_whitespace().any(|known| known == name);
    if lists(KNOWN) {
        return;
    }
    let is_off = matches!(value.as_str(), "" | "false" | "0" | "no");
    match lists(MISSING) {
        true if is_off => {}
        true => notes.add(format!(
            "the attribute {name:?} is not supported and was left out"
        )),
        false => notes.add(format!(
            "the attribute {name:?} is not known and was left out"
        )),
    }
}
