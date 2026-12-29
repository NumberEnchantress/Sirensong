use super::*;

/// A library of many folders, some inside others, and loose playlists of
/// every size, built as `graph` builds one.
fn big_library() -> Vec<Node> {
    let mut nodes = Vec::new();
    let add = |nodes: &mut Vec<Node>, parent: Option<usize>, holds: bool, songs: u32| {
        let index = nodes.len();
        nodes.push(Node {
            key: format!("n{index}"),
            kind: if holds {
                Kind::Folder(format!("f{index}"))
            } else {
                Kind::Item(Page::Playlist(format!("p{index}")))
            },
            name: format!("n{index}"),
            image: None,
            round: false,
            songs: Some(songs),
            takes_songs: false,
            parent,
            children: Vec::new(),
            depth: parent.map_or(0, |parent: usize| nodes[parent].depth + 1),
            focus: true,
            away: false,
            entry: None,
            listened: None,
            matched: false,
            tint: Tint::Plain,
            radius: if holds {
                12.0
            } else {
                4.5 + (songs as f32).sqrt() * 0.2
            },
        });
        if let Some(parent) = parent {
            nodes[parent].children.push(index);
        }
        index
    };
    let root = add(&mut nodes, None, true, 0);
    for folder in 0..6 {
        let outer = add(&mut nodes, Some(root), true, 0);
        for song in 0..30 {
            add(&mut nodes, Some(outer), false, song * 7);
        }
        if folder % 2 == 0 {
            let inner = add(&mut nodes, Some(outer), true, 0);
            for song in 0..12 {
                add(&mut nodes, Some(inner), false, song * 31);
            }
        }
    }
    for song in 0..40 {
        add(&mut nodes, Some(root), false, song * 3);
    }
    nodes
}

/// With a folder open, the way back out to a much larger rest of the
/// Library moves further out rather than spreading the folder's own tree,
/// and nothing overlaps.
#[test]
fn the_way_out_never_spreads_the_open_folders_tree() {
    let mut nodes = big_library();
    let alone = radial(&nodes, 2.0);
    let add = |nodes: &mut Vec<Node>, parent: usize, holds: bool| {
        let index = nodes.len();
        let mut node = nodes[if holds { 1 } else { 2 }].clone();
        node.key = format!("away{index}");
        node.parent = Some(parent);
        node.children = Vec::new();
        node.depth = nodes[parent].depth + 1;
        node.away = true;
        node.focus = false;
        nodes.push(node);
        nodes[parent].children.push(index);
        index
    };
    let up = add(&mut nodes, 0, true);
    for _ in 0..80 {
        let folder = add(&mut nodes, up, true);
        for _ in 0..4 {
            add(&mut nodes, folder, false);
        }
    }
    let tree = radial(&nodes, 2.0);
    assert!((tree[1].at.length() - alone[1].at.length()).abs() < 0.01);
    for x in 0..nodes.len() {
        for y in x + 1..nodes.len() {
            let apart = (tree[x].at - tree[y].at).length() + 0.5;
            assert!(
                apart >= tree[x].radius + tree[y].radius + GAP,
                "{x} and {y}"
            );
        }
    }
}

/// However large the library, no two nodes of the round tree overlap, and
/// in circles each folder holds what is in it while nothing else overlaps;
/// a node grown under the pointer keeps the gap to the others.
#[test]
fn large_libraries_lay_out_without_overlaps() {
    let nodes = big_library();
    let clear = |places: &[Place], x: usize, y: usize| {
        (places[x].at - places[y].at).length() + 0.5 >= places[x].radius + places[y].radius + GAP
    };
    let mut tree = radial(&nodes, 2.0);
    // Every level of folders is the same step further out, the first too.
    let step = tree[1].at.length();
    for (index, node) in nodes.iter().enumerate().skip(1) {
        if !node.children.is_empty() {
            let out = tree[index].at.length();
            assert!(
                (out - step * node.depth as f32).abs() < 0.01,
                "{index} is off its ring"
            );
        }
    }
    for x in 0..nodes.len() {
        for y in x + 1..nodes.len() {
            assert!(clear(&tree, x, y), "the tree overlaps {x} and {y}");
        }
    }
    make_room(&mut tree, &nodes, 20, 60.0, false);
    assert_eq!(tree[20].radius, 60.0);
    for x in 0..nodes.len() {
        for y in x + 1..nodes.len() {
            assert!(clear(&tree, x, y), "growing 20 overlaps {x} and {y}");
        }
    }

    let circles = nested(&nodes, 2.0);
    for (index, node) in nodes.iter().enumerate() {
        for &child in &node.children {
            let reach = (circles[child].at - circles[index].at).length() + circles[child].radius;
            assert!(
                reach <= circles[index].radius + 0.5,
                "{child} leaves {index}"
            );
        }
        for (position, &x) in node.children.iter().enumerate() {
            for &y in &node.children[position + 1..] {
                let apart = (circles[x].at - circles[y].at).length();
                assert!(
                    apart + 0.5 >= circles[x].radius + circles[y].radius,
                    "{x} and {y}"
                );
            }
        }
    }

    // In circles a hovered playlist's neighbours step aside inside their
    // folder, a folder beside it taking all it holds along.
    let leaf = nodes[1].children[nodes[1].children.len() - 2];
    let mut grown = circles.clone();
    make_room(&mut grown, &nodes, leaf, 40.0, true);
    for (index, node) in nodes.iter().enumerate() {
        for &child in &node.children {
            let held = grown[child].at - grown[index].at;
            let was = circles[child].at - circles[index].at;
            assert!(
                index == 1 || (held - was).length() < 0.01,
                "{child} left its place in {index}"
            );
        }
    }
    let inside = &nodes[1].children;
    for &child in inside {
        let reach = (grown[child].at - grown[1].at).length() + grown[child].radius;
        assert!(reach <= grown[1].radius + 0.5, "{child} left its folder");
    }
    for (position, &x) in inside.iter().enumerate() {
        for &y in &inside[position + 1..] {
            assert!(
                clear(&grown, x, y),
                "{x} and {y} overlap after growing {leaf}"
            );
        }
    }
}

/// Sized by listening, with a folder open: the Library on the way back out
/// holds everything but sets no one's size, a folder is weighed against
/// folders and a playlist against playlists, so the playlist heard most is
/// as large as the folder heard most, and one never heard is the smallest.
#[test]
fn listening_sizes_weigh_like_against_like() {
    let mut nodes = big_library();
    let leaves: Vec<usize> = (1..nodes.len())
        .filter(|index| !nodes[*index].holds())
        .take(3)
        .collect();
    for node in &mut nodes {
        node.listened = Some(0);
    }
    nodes[leaves[0]].listened = Some(3_600_000);
    nodes[leaves[1]].listened = Some(900_000);
    let folder = nodes[leaves[0]].parent.unwrap();
    nodes[folder].listened = Some(4_500_000);
    // The way back out, holding everything.
    let away = nodes.len();
    nodes.push(Node {
        key: "library".into(),
        kind: Kind::Library,
        away: true,
        listened: Some(100 * 3_600_000),
        ..nodes[folder].clone()
    });
    size_by_listening(&mut nodes);
    assert_eq!(nodes[leaves[0]].radius, LOUDEST, "the playlist heard most");
    assert_eq!(nodes[folder].radius, LOUDEST, "the folder heard most");
    let half = (QUIET * QUIET + (LOUDEST * LOUDEST - QUIET * QUIET) * 0.25).sqrt();
    assert!(
        (nodes[leaves[1]].radius - half).abs() < 1e-3,
        "area follows time"
    );
    assert_eq!(nodes[leaves[2]].radius, QUIET, "never heard");
    assert_eq!(nodes[away].radius, 12.0, "the Library keeps its size");
}

/// A library shaped as one kept by hand: loose playlists beside the root,
/// folders of hundreds and of a few on the first ring, and folders within
/// folders further out, sized as `graph` sizes them.
fn shaped() -> Vec<Node> {
    let mut n: Vec<Node> = Vec::new();
    let mut proto = big_library();
    let (folder, item) = (proto.remove(0), proto.remove(1));
    let add = |n: &mut Vec<Node>, parent: Option<usize>, holds: bool, songs: u32| {
        let mut node = if holds { folder.clone() } else { item.clone() };
        node.children.clear();
        node.parent = parent;
        node.depth = parent.map_or(0, |p: usize| n[p].depth + 1);
        node.songs = Some(songs);
        node.key = format!("k{}", n.len());
        let at = n.len();
        n.push(node);
        if let Some(p) = parent {
            n[p].children.push(at);
        }
        at
    };
    let root = add(&mut n, None, true, 0);
    for s in 0..3 {
        add(&mut n, Some(root), false, 40 * s);
    }
    for count in [300usize, 110, 25, 6] {
        let f = add(&mut n, Some(root), true, 0);
        for s in 0..count {
            add(&mut n, Some(f), false, (s as u32 * 13) % 300);
        }
    }
    for (subs, each, deep) in [(6usize, 8usize, 0usize), (9, 5, 2), (4, 22, 3)] {
        let f = add(&mut n, Some(root), true, 0);
        for s in 0..4 {
            add(&mut n, Some(f), false, s * 50);
        }
        for k in 0..subs {
            let g = add(&mut n, Some(f), true, 0);
            for s in 0..(each + k) {
                add(&mut n, Some(g), false, (s as u32 * 31) % 260);
            }
            if k < deep {
                for j in 0..4 {
                    let h = add(&mut n, Some(g), true, 0);
                    for s in 0..(3 + j) {
                        add(&mut n, Some(h), false, (s as u32 * 47) % 260);
                    }
                    if j == 0 {
                        let i = add(&mut n, Some(h), true, 0);
                        for s in 0..5 {
                            add(&mut n, Some(i), false, s * 40);
                        }
                    }
                }
            }
        }
    }
    let deepest = n.iter().map(|x| x.depth).max().unwrap().min(6);
    for x in &mut n {
        let h = deepest.saturating_sub(x.depth) as f32;
        x.radius = if x.depth == 0 {
            10.0 + 3.0 * h
        } else if x.holds() {
            7.0 + 3.0 * h
        } else {
            4.5 + 1.6 * h + (x.songs.map_or(0.0, |s| (s as f32).sqrt() * 0.2)).min(3.0)
        };
    }
    n
}

/// With Bigger nodes near the centre, a playlist's size goes by its ring:
/// every one nearer the centre is larger than any further out, in a folder
/// of hundreds or of three, and smaller than its own ring's folders. One
/// beside the root is nearly as large as the folders there.
#[test]
fn playlists_step_down_ring_by_ring_whatever_their_folder() {
    let nodes = grow_near_centre(shaped(), true);
    let places = radial(&nodes, 2.0);
    let sizes = |depth: usize, holds: bool| {
        nodes
            .iter()
            .zip(&places)
            .filter(|(node, _)| node.depth == depth && node.holds() == holds)
            .map(|(_, place)| place.radius)
            .collect::<Vec<f32>>()
    };
    let most = |sizes: &[f32]| sizes.iter().copied().fold(0.0f32, f32::max);
    let least = |sizes: &[f32]| sizes.iter().copied().fold(f32::INFINITY, f32::min);
    let deepest = nodes.iter().map(|node| node.depth).max().unwrap();
    for depth in 1..deepest {
        let (near, far) = (sizes(depth, false), sizes(depth + 1, false));
        assert!(
            least(&near) > most(&far),
            "ring {depth}: {} over {}",
            least(&near),
            most(&far)
        );
        let folders = sizes(depth, true);
        if !folders.is_empty() {
            assert!(most(&near) < most(&folders), "ring {depth}");
        }
    }
    assert!(most(&sizes(1, false)) > most(&sizes(1, true)) * 0.75);
    assert!(nodes[0].radius > most(&sizes(1, true)));
    for a in 0..places.len() {
        for b in 0..a {
            let apart = (places[a].at - places[b].at).length();
            assert!(
                apart >= places[a].radius + places[b].radius,
                "{a} and {b} overlap"
            );
        }
    }
}

/// Each folder where the colours start takes an even share of the
/// rainbow, with one share more for what lies loose there; each folder
/// shares its own part again among the folders in it, and what lies loose
/// in it takes its colour. From a folder, only what it holds is coloured.
#[test]
fn folders_share_the_rainbow_and_share_their_own_part_again() {
    // A, holding the folder a1 (holding x) and y; B; z, loose; a kind's
    // branch the Library does not list, holding w; and one it does,
    // holding the folder C and v.
    let rows = [
        (0, Role::Folder),
        (1, Role::Folder),
        (2, Role::Item),
        (1, Role::Item),
        (0, Role::Folder),
        (0, Role::Item),
        (0, Role::Aside),
        (1, Role::Item),
        (0, Role::Branch),
        (1, Role::Folder),
        (1, Role::Item),
    ];
    let hue = |tint: Tint| match tint {
        Tint::Band { hue, .. } => hue,
        other => panic!("{other:?}"),
    };
    let from_top = tints(&rows, None);
    let share = RAINBOW / 3.0;
    assert!((hue(from_top[0]) - share / 2.0).abs() < 1e-5, "A, first");
    assert!((hue(from_top[4]) - share * 1.5).abs() < 1e-5, "B, second");
    assert_eq!(from_top[5], Tint::Loose, "z, loose");
    let a1 = hue(from_top[1]);
    assert!(a1 > 0.0 && a1 < share / 2.0, "a1 within A's share: {a1}");
    assert_eq!(from_top[2], from_top[1], "x takes a1's colour");
    assert_eq!(from_top[3], from_top[0], "y takes A's colour");
    assert_eq!(from_top[6], Tint::Plain, "no share");
    assert_eq!(from_top[7], Tint::Plain, "nor what it holds");
    assert_eq!(from_top[8], Tint::Plain, "a listed branch takes no share");
    assert!(
        (hue(from_top[9]) - RAINBOW / 4.0).abs() < 1e-5,
        "what it holds shares the rainbow afresh"
    );
    assert_eq!(from_top[10], Tint::Loose);

    let from_a = tints(&rows, Some(0));
    for outside in [0, 4, 5, 6, 7, 8, 9, 10] {
        assert_eq!(from_a[outside], Tint::Plain);
    }
    assert!(
        (hue(from_a[1]) - RAINBOW / 4.0).abs() < 1e-5,
        "a1 and the loose y share the whole rainbow"
    );
    assert_eq!(from_a[3], Tint::Loose);
}

/// The first folders are in the starkest colours there are; those inside
/// them are their own swatches, within their folder's part of the wheel,
/// each beside the next a shade apart.
#[test]
fn the_first_folders_are_stark_and_those_inside_stand_apart() {
    // A, holding a1, a2 and a3; B.
    let rows = [
        (0, Role::Folder),
        (1, Role::Folder),
        (1, Role::Folder),
        (1, Role::Folder),
        (0, Role::Folder),
    ];
    let tinted = tints(&rows, None);
    for palette in [theme::Palette::dark(), theme::Palette::light()] {
        let hsva = |at: usize| {
            egui::ecolor::Hsva::from(tint_colour(tinted[at], &palette).expect("coloured"))
        };
        for first in [0, 4] {
            assert!(hsva(first).s > 0.99, "{:?}", hsva(first));
            assert!(hsva(first).v > 0.84, "{:?}", hsva(first));
        }
        assert!((hsva(0).h - hsva(4).h).abs() > 0.45, "as far apart as can be");
        for (inside, next) in [(1, 2), (2, 3)] {
            assert!(hsva(inside).h < 0.5, "within A's half");
            assert!(hsva(inside).h < hsva(next).h);
            assert!((hsva(inside).v - hsva(next).v).abs() > 0.1, "a shade apart");
        }
    }
    let swatch_of = |at: usize| {
        let palette = theme::Palette::dark();
        swatch(&palette, tint_colour(tinted[at], &palette).expect("coloured"), 1.0)
    };
    assert_eq!(swatch_of(0).a(), 255, "solid, so nothing mixes");
    assert_ne!(swatch_of(1), swatch_of(2));
}

/// A folder's colour of its own takes the place of its share of the
/// rainbow, and the folders beside it keep theirs; what lies loose in it
/// takes the colour itself, and the folders inside it shades of it, each
/// level apart and every other one beside another a shade more, unless
/// they have colours of their own (round 170).
#[test]
fn a_folders_own_colour_replaces_its_tint_and_what_it_holds_follows_in_shades() {
    // A, holding x, the folders a1 (holding y and the folder a11, holding
    // z) and a2 and a3; B; w, loose.
    let rows = [
        (0, Role::Folder),
        (1, Role::Item),
        (1, Role::Folder),
        (2, Role::Item),
        (2, Role::Folder),
        (3, Role::Item),
        (1, Role::Folder),
        (1, Role::Folder),
        (0, Role::Folder),
        (0, Role::Item),
    ];
    let pink = Color32::from_rgb(0xE8, 0x5A, 0xB4);
    let mut own = vec![None; rows.len()];
    own[0] = Some(pink);
    let automatic = tints(&rows, None);
    let tinted = tints_with(&rows, None, &own);
    assert_eq!(
        tinted[0],
        Tint::Own {
            colour: pink,
            shade: 0,
            odd: false,
            loose: false
        }
    );
    assert_eq!(tinted[8], automatic[8], "B keeps its share");
    assert_eq!(tinted[9], automatic[9], "w stays loose");
    assert_eq!(tinted[1], tinted[0], "x takes A's colour");
    assert_eq!(tinted[3], tinted[2], "y takes a1's");
    assert_eq!(tinted[5], tinted[4], "z takes a11's");
    for palette in [theme::Palette::dark(), theme::Palette::light()] {
        let colour = |at: usize| tint_colour(tinted[at], &palette).expect("coloured");
        let hsva = |at: usize| egui::ecolor::Hsva::from(colour(at));
        assert_eq!(colour(0), pink, "the colour itself");
        for inside in [2, 4, 6, 7] {
            assert_ne!(colour(inside), pink, "a shade of it");
            assert!((hsva(inside).h - hsva(0).h).abs() < 0.02, "the same hue");
            if palette.dark {
                assert!(hsva(inside).v >= 0.39, "reads on a dark theme");
            }
        }
        assert!(
            (hsva(4).v - hsva(2).v).abs() > 0.1,
            "a level down, a shade on"
        );
        assert!((hsva(6).v - hsva(2).v).abs() > 0.05, "a2 beside a1, apart");
    }
    // A folder inside with a colour of its own keeps it, and what it holds
    // follows that.
    let blue = Color32::from_rgb(0x33, 0x66, 0xFF);
    own[4] = Some(blue);
    let tinted = tints_with(&rows, None, &own);
    let palette = theme::Palette::dark();
    assert_eq!(tint_colour(tinted[4], &palette), Some(blue));
    assert_eq!(tint_colour(tinted[5], &palette), Some(blue));
    assert_ne!(tint_colour(tinted[2], &palette), Some(blue));
}

/// A playlist's own colour beats its folder's, whether the folder's is its
/// share of the rainbow or a colour of its own; one loose where the
/// colours start still counts as loose, for the box behind what is.
#[test]
fn a_playlists_own_colour_beats_its_folders() {
    // A, holding x and y; z, loose.
    let rows = [
        (0, Role::Folder),
        (1, Role::Item),
        (1, Role::Item),
        (0, Role::Item),
    ];
    let palette = theme::Palette::dark();
    let pink = Color32::from_rgb(0xE8, 0x5A, 0xB4);
    let green = Color32::from_rgb(0x22, 0xAA, 0x44);
    let mut own = vec![None; rows.len()];
    own[1] = Some(green);
    own[3] = Some(green);
    let tinted = tints_with(&rows, None, &own);
    assert!(matches!(tinted[0], Tint::Band { .. }));
    assert_eq!(tint_colour(tinted[1], &palette), Some(green));
    assert_eq!(tinted[2], tinted[0], "y takes A's");
    assert_eq!(tint_colour(tinted[3], &palette), Some(green));
    assert!(tinted[3].loose(), "z is still loose");
    assert!(!tinted[1].loose());
    own[0] = Some(pink);
    let tinted = tints_with(&rows, None, &own);
    assert_eq!(
        tint_colour(tinted[1], &palette),
        Some(green),
        "x keeps its own"
    );
    assert_eq!(
        tint_colour(tinted[2], &palette),
        Some(pink),
        "y takes A's own"
    );
    // Back to automatic: none of their own, the tints the map gave them.
    assert_eq!(tints_with(&rows, None, &[]), tints(&rows, None));
    assert_eq!(
        tints_with(&rows, None, &vec![None; rows.len()]),
        tints(&rows, None)
    );
}

/// Colours that start at an open folder with a colour of its own start from
/// that colour: what it holds takes the colour and its shades as it does
/// when the colours start higher up, and what lies loose in it is still
/// loose where they start. A folder with none starts a fresh rainbow, as
/// before.
#[test]
fn colours_starting_at_a_folder_of_its_own_colour_follow_it() {
    // A, holding x, the folder a1 (holding y) and the folder a2; B.
    let rows = [
        (0, Role::Folder),
        (1, Role::Item),
        (1, Role::Folder),
        (2, Role::Item),
        (1, Role::Folder),
        (0, Role::Folder),
    ];
    let pink = Color32::from_rgb(0xE8, 0x5A, 0xB4);
    let mut own = vec![None; rows.len()];
    own[0] = Some(pink);
    let from_top = tints_with(&rows, None, &own);
    let from_a = tints_with(&rows, Some(0), &own);
    for palette in [theme::Palette::dark(), theme::Palette::light()] {
        for inside in 1..=4 {
            assert_eq!(
                tint_colour(from_a[inside], &palette),
                tint_colour(from_top[inside], &palette),
                "row {inside} as it is below A"
            );
        }
        assert_eq!(tint_colour(from_a[1], &palette), Some(pink), "x");
        assert_ne!(tint_colour(from_a[2], &palette), Some(pink), "a1, a shade");
    }
    assert_eq!(from_a[2], from_top[2]);
    assert_eq!(from_a[4], from_top[4]);
    assert!(from_a[1].loose(), "x, loose where the colours start");
    assert!(!from_a[3].loose(), "y, in a1");
    // With no colour of its own, A's folders share out a fresh rainbow.
    assert_eq!(tints_with(&rows, Some(0), &[]), tints(&rows, Some(0)));
    assert!(matches!(from_a[5], Tint::Plain), "B lies outside");
    assert!(matches!(
        tints(&rows, Some(0))[2],
        Tint::Band { level: 1, .. }
    ));
}

/// A click falls in a folder's band between its rings and across its
/// angles, where those cross the left, too.
#[test]
fn a_band_holds_what_lies_across_its_angles_and_between_its_rings() {
    let band = Band {
        folder: "f".into(),
        hub: Pos2::ZERO,
        inner: 10.0,
        outer: 20.0,
        from: -0.5,
        to: 0.5,
    };
    assert!(band.contains(Pos2::new(15.0, 0.0)));
    assert!(!band.contains(Pos2::new(5.0, 0.0)), "inside its inner ring");
    assert!(!band.contains(Pos2::new(25.0, 0.0)), "beyond its outer ring");
    assert!(!band.contains(Pos2::new(0.0, 15.0)), "another angle");
    let left = Band {
        from: PI - 0.5,
        to: PI + 0.5,
        ..band
    };
    assert!(left.contains(Pos2::new(-15.0, 2.0)));
    assert!(left.contains(Pos2::new(-15.0, -2.0)));
    let whole = Band {
        from: 0.0,
        to: TAU,
        inner: 0.0,
        ..left
    };
    assert!(whole.contains(Pos2::new(3.0, -4.0)));
}

/// Nothing overlaps another in `places`, for the nodes that are drawn.
fn overlapping(nodes: &[Node], places: &[Place]) -> Option<(usize, usize)> {
    for a in 0..nodes.len() {
        for b in a + 1..nodes.len() {
            let apart = (places[a].at - places[b].at).length();
            if apart + 0.5 < places[a].radius + places[b].radius {
                return Some((a, b));
            }
        }
    }
    None
}

/// What lies loose beside folders takes a branch of its own: its spoke
/// leaves the folder that holds it, and what it holds gathers out along
/// that spoke rather than round the folder, overlapping nothing; nearer,
/// the spoke ends short of the folders beside it.
#[test]
fn what_lies_loose_takes_a_branch_of_its_own() {
    use crate::settings::MapLeaves;
    let nodes = big_library();
    let loose: Vec<usize> = nodes[0]
        .children
        .iter()
        .copied()
        .filter(|child| nodes[*child].children.is_empty())
        .collect();
    let folders: Vec<usize> = nodes[0]
        .children
        .iter()
        .copied()
        .filter(|child| !nodes[*child].children.is_empty())
        .collect();
    for leaves in [MapLeaves::Line, MapLeaves::Grid, MapLeaves::Clump] {
        for near in [false, true] {
            let how = Arrange { leaves, loose: true, near };
            let (places, spokes) = arrange(&nodes, 2.0, how);
            assert_eq!(places.len(), nodes.len());
            assert_eq!(overlapping(&nodes, &places), None, "{how:?}");
            // One spoke from the root, and one from each folder holding
            // both playlists and folders.
            assert_eq!(spokes.len(), 1 + 3, "{how:?}");
            let (parent, first, hub, _) = spokes
                .iter()
                .copied()
                .find(|(parent, _, _, _)| *parent == 0)
                .expect("the root's spoke");
            assert_eq!((parent, first), (0, loose[0]));
            let out = hub.at.normalized();
            for leaf in &loose {
                // Rows are arcs across the slice, out past the hub.
                let along = if leaves == MapLeaves::Clump {
                    places[*leaf].at.dot(out)
                } else {
                    places[*leaf].at.length()
                };
                assert!(along >= hub.at.length() - 1.0, "{how:?}: {along} inside the hub");
            }
            let folder_at = places[folders[0]].at.length();
            if near {
                assert!(hub.at.length() < folder_at - 1.0, "{how:?}");
            } else {
                assert!((hub.at.length() - folder_at).abs() < 1.0, "{how:?}");
            }
        }
    }
    // Without its own branch, nothing changes from before.
    assert_eq!(arrange(&nodes, 2.0, Arrange::default()).1.len(), 0);
}

/// In a line, what a folder holds runs from the centre out in the
/// Library's order: one after the other in a short one, row by row in a
/// long one.
#[test]
fn a_folders_playlists_line_up_from_the_centre_in_order() {
    let nodes = big_library();
    let how = Arrange {
        leaves: crate::settings::MapLeaves::Line,
        loose: true,
        near: false,
    };
    let (places, _) = arrange(&nodes, 2.0, how);
    for folder in nodes[0].children.iter().filter(|kid| !nodes[**kid].children.is_empty()) {
        let leaves: Vec<usize> = nodes[*folder]
            .children
            .iter()
            .copied()
            .filter(|kid| nodes[*kid].children.is_empty())
            .collect();
        for pair in leaves.windows(2) {
            let (a, b) = (places[pair[0]].at.length(), places[pair[1]].at.length());
            assert!(a < b + 0.5, "{} before {}: {a} > {b}", pair[0], pair[1]);
        }
    }
}

/// A root holding folders of these many playlists each.
fn folders_of(sizes: &[usize]) -> Vec<Node> {
    let model = big_library();
    let copy = |from: usize, parent: Option<usize>, key: usize| Node {
        key: format!("n{key}"),
        parent,
        children: Vec::new(),
        depth: parent.map_or(0, |parent| if parent == 0 { 1 } else { 2 }),
        ..model[from].clone()
    };
    let mut nodes = vec![copy(0, None, 0)];
    for size in sizes {
        let folder = nodes.len();
        nodes.push(copy(1, Some(0), folder));
        nodes[0].children.push(folder);
        for song in 0..*size {
            let leaf = nodes.len();
            nodes.push(copy(2 + song % 30, Some(folder), leaf));
            nodes[folder].children.push(leaf);
        }
    }
    nodes
}

/// As the map comes, and with Line saved from before, a long folder fills
/// its slice from edge to edge all the way out, more in each row than in
/// the one inside it, rather than running out in a block with the slice
/// empty beside it; a short one is a single line.
#[test]
fn a_long_folder_fills_its_slice_by_default() {
    let saved: crate::settings::Settings =
        serde_json::from_str("{\"home\":{\"map_leaves\":\"line\"}}").expect("settings");
    for home in [crate::settings::Settings::default().home, saved.home] {
        let how = Arrange {
            leaves: home.map_leaves,
            loose: home.map_loose_branch,
            near: home.map_loose_near,
        };
        for sizes in [&[100, 200][..], &[100, 6, 200, 30, 12, 60, 3]] {
            let nodes = folders_of(sizes);
            let (places, _) = arrange(&nodes, 2.0, how);
            assert_eq!(overlapping(&nodes, &places), None, "{sizes:?}");
            // The width each folder keeps to its narrowest row; the slices
            // share out the whole circle, so these must come near it.
            let mut kept = 0.0;
            for folder in nodes[0].children.iter().copied() {
                let held = &nodes[folder].children;
                let towards = places[folder].at.angle();
                let mut rows: Vec<(f32, Vec<f32>)> = Vec::new();
                for leaf in held {
                    let at = places[*leaf].at;
                    let turn = (at.angle() - towards + PI).rem_euclid(TAU) - PI;
                    match rows.last_mut() {
                        Some((out, turns)) if (*out - at.length()).abs() < 0.5 => turns.push(turn),
                        _ => rows.push((at.length(), vec![turn])),
                    }
                }
                if held.len() <= LINE_HOLDS {
                    assert_eq!(rows.len(), held.len(), "one line");
                    continue;
                }
                let widths: Vec<f32> = rows
                    .iter()
                    .filter(|(_, turns)| turns.len() > 1)
                    .map(|(_, turns)| {
                        let n = turns.len() as f32;
                        (turns[turns.len() - 1] - turns[0]) * n / (n - 1.0)
                    })
                    .collect();
                kept += widths.iter().copied().fold(f32::INFINITY, f32::min);
                if held.len() >= 100 {
                    let (first, last) = (rows[0].1.len(), rows[rows.len() - 2].1.len());
                    assert!(last > first, "{first} in the first row, {last} further out");
                }
            }
            assert!(kept > TAU * 0.8, "{sizes:?}: {:.2} of the circle filled", kept / TAU);
        }
    }
}

/// In a grid, a folder's playlists lie in arcs across its whole slice:
/// each row reaches the same two edges, its playlists evenly spread, and
/// the rows hold more as the slice widens outward, overlapping nothing.
#[test]
fn a_folders_grid_follows_its_slice_out_from_the_centre() {
    let nodes = big_library();
    for loose in [true, false] {
        let how = Arrange {
            leaves: crate::settings::MapLeaves::Grid,
            loose,
            near: false,
        };
        let (places, _) = arrange(&nodes, 2.0, how);
        assert_eq!(overlapping(&nodes, &places), None, "loose {loose}");
        let mut checked = 0;
        for folder in (1..nodes.len()).filter(|index| !nodes[*index].children.is_empty()) {
            let leaves: Vec<usize> = nodes[folder]
                .children
                .iter()
                .copied()
                .filter(|kid| nodes[*kid].children.is_empty())
                .collect();
            if leaves.len() < 8 {
                continue;
            }
            // Rows by distance from the centre, nearest first.
            let mut rows: Vec<(f32, Vec<f32>)> = Vec::new();
            for leaf in &leaves {
                let at = places[*leaf].at;
                let angle = at.y.atan2(at.x);
                match rows.iter_mut().find(|(r, _)| (r - at.length()).abs() < 0.5) {
                    Some((_, angles)) => angles.push(angle),
                    None => rows.push((at.length(), vec![angle])),
                }
            }
            rows.sort_by(|a, b| a.0.total_cmp(&b.0));
            assert!(rows.len() >= 2, "folder {folder}: {} rows", rows.len());
            let mut edges = Vec::new();
            for (row, (_, angles)) in rows.iter_mut().enumerate() {
                // Unwrapped about the row's first angle.
                let first = angles[0];
                for angle in angles.iter_mut() {
                    *angle = first + (*angle - first + PI).rem_euclid(TAU) - PI;
                }
                angles.sort_by(f32::total_cmp);
                let n = angles.len() as f32;
                let step = if angles.len() > 1 {
                    (angles[angles.len() - 1] - angles[0]) / (n - 1.0)
                } else {
                    0.0
                };
                for pair in angles.windows(2) {
                    assert!(
                        (pair[1] - pair[0] - step).abs() < 1e-3,
                        "folder {folder} row {row}: evenly spread"
                    );
                }
                if angles.len() > 1 {
                    edges.push((angles[0] - step / 2.0, angles[angles.len() - 1] + step / 2.0));
                }
            }
            for pair in edges.windows(2) {
                let close = |a: f32, b: f32| (a - b + PI).rem_euclid(TAU) - PI;
                assert!(
                    close(pair[0].0, pair[1].0).abs() < 1e-3
                        && close(pair[0].1, pair[1].1).abs() < 1e-3,
                    "folder {folder}: every row reaches the slice's edges"
                );
            }
            let counts: Vec<usize> = rows.iter().map(|(_, angles)| angles.len()).collect();
            for pair in counts[..counts.len() - 1].windows(2) {
                assert!(pair[0] <= pair[1], "folder {folder}: rows grow outward {counts:?}");
            }
            checked += 1;
        }
        assert!(checked > 0, "some folder holds enough for rows");
    }
}

/// A root holding folders of these many playlists, and this many loose.
fn folders_and_loose(sizes: &[usize], loose: usize) -> Vec<Node> {
    let mut nodes = folders_of(sizes);
    let model = big_library();
    for song in 0..loose {
        let leaf = nodes.len();
        nodes.push(Node {
            key: format!("n{leaf}"),
            parent: Some(0),
            children: Vec::new(),
            depth: 1,
            ..model[2 + song % 30].clone()
        });
        nodes[0].children.push(leaf);
    }
    nodes
}

/// The box behind what lies loose is a wedge as the folders beside it
/// are: from the ring they start on, with the gap on either side that
/// they keep from each other, and all it holds inside its edges, with
/// one, a few or many loose, in each way of laying them out, near the
/// centre or not.
#[test]
fn the_loose_box_lines_up_with_the_folders_beside_it() {
    use crate::settings::MapLeaves;
    for loose in [1, 4, 40] {
        for leaves in [MapLeaves::Line, MapLeaves::Grid, MapLeaves::Clump] {
            for near in [false, true] {
                let how = Arrange {
                    leaves,
                    loose: true,
                    near,
                };
                let case = format!("{loose} loose, {how:?}");
                let nodes = folders_and_loose(&[30, 12, 20, 8, 25], loose);
                let (places, spokes) = arrange(&nodes, 2.0, how);
                let (_, _, hub, span) = spokes
                    .iter()
                    .copied()
                    .find(|(parent, _, _, _)| *parent == 0)
                    .expect("the root's spoke");
                let reach = |index: usize| (places[index].at, places[index].radius + 4.0);
                let beside: Vec<Wedge> = nodes[0]
                    .children
                    .iter()
                    .copied()
                    .filter(|child| !nodes[*child].children.is_empty())
                    .map(|folder| {
                        let held: Vec<_> = nodes[folder]
                            .children
                            .iter()
                            .map(|leaf| reach(*leaf))
                            .collect();
                        folder_wedge(reach(folder), &held)
                    })
                    .collect();
                let held: Vec<(Vec2, f32, f32)> = nodes[0]
                    .children
                    .iter()
                    .copied()
                    .filter(|child| nodes[*child].children.is_empty())
                    .map(|leaf| (reach(leaf).0, reach(leaf).1, 0.0))
                    .collect();
                assert_eq!(held.len(), loose);
                let wedge = loose_wedge(hub.at, span, &held, &beside);
                let towards = hub.at.y.atan2(hub.at.x);
                let turn = |angle: f32| turn_from(vec2(angle.cos(), angle.sin()), towards);
                let (from, to) = (turn(wedge.from), turn(wedge.to));
                // The same ring as the folders, or nearer the centre with
                // what it holds when that comes nearer.
                let ring = beside
                    .iter()
                    .map(|wedge| wedge.inner)
                    .fold(f32::MAX, f32::min);
                if near {
                    assert!(
                        wedge.inner <= ring + 0.5,
                        "{case}: {} past {ring}",
                        wedge.inner
                    );
                } else {
                    assert!(
                        (wedge.inner - ring).abs() < 0.5,
                        "{case}: {} not {ring}",
                        wedge.inner
                    );
                }
                assert!(
                    wedge.inner < hub.at.length(),
                    "{case}: the spoke reaches the box"
                );
                // Everything it holds inside its edges.
                for (at, reach, _) in &held {
                    let spread = spread_of(*at, *reach);
                    let angle = turn_from(*at, towards);
                    assert!(
                        at.length() - reach >= wedge.inner,
                        "{case}: inside the inner edge"
                    );
                    assert!(
                        angle - spread >= from - 1e-4 && angle + spread <= to + 1e-4,
                        "{case}: across"
                    );
                }
                // The gaps either side as wide as between the folders.
                let mut around: Vec<(f32, f32)> = beside
                    .iter()
                    .map(|wedge| (turn(wedge.from), turn(wedge.to)))
                    .collect();
                around.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut gaps: Vec<f32> = around
                    .windows(2)
                    .map(|pair| pair[1].0 - pair[0].1)
                    .collect();
                gaps.sort_by(f32::total_cmp);
                let left = around
                    .iter()
                    .filter(|(a, b)| a + b < 0.0)
                    .map(|w| from - w.1)
                    .fold(f32::MAX, f32::min);
                let right = around
                    .iter()
                    .filter(|(a, b)| a + b > 0.0)
                    .map(|w| w.0 - to)
                    .fold(f32::MAX, f32::min);
                assert!(
                    left >= -1e-3 && right >= -1e-3,
                    "{case}: overlaps a folder: {left} {right}"
                );
                let (least, most) = (gaps[0], gaps[gaps.len() - 1]);
                for side in [left, right] {
                    assert!(
                        side >= least * 0.5 && side <= most,
                        "{case}: a gap of {side}, folders keep {least} to {most}"
                    );
                }
                assert!(
                    (left - right).abs() < 1e-3,
                    "{case}: gaps {left} and {right}"
                );
            }
        }
    }
}

/// An empty folder is laid out as a folder, not taken for a playlist: it
/// keeps a place of its own, overlapping nothing, in every arrangement, and
/// as a circle it keeps room for its name.
#[test]
fn an_empty_folder_keeps_a_place_of_its_own() {
    let nodes = folders_of(&[4, 0, 4]);
    // The root, the first folder and its four, then the empty one.
    let empty = 6;
    assert!(matches!(nodes[empty].kind, Kind::Folder(_)));
    assert!(nodes[empty].children.is_empty() && nodes[empty].container());
    for leaves in [
        crate::settings::MapLeaves::Clump,
        crate::settings::MapLeaves::Line,
        crate::settings::MapLeaves::Grid,
    ] {
        let how = Arrange {
            leaves,
            loose: true,
            near: false,
        };
        let (places, _) = arrange(&nodes, 2.0, how);
        assert_eq!(overlapping(&nodes, &places), None, "{leaves:?}");
        assert!(places[empty].at.length() > 0.5, "{leaves:?}: at the centre");
    }
    let circles = nested(&nodes, 2.0);
    assert!(circles[empty].radius >= NAME_BAND / 2.0 + GAP);
}
