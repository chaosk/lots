//! Where the seats go, and where a dragged one would land. All lengths are in
//! CSS pixels, measured from the top left of the circle's box.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub fn distance(self, other: Self) -> f64 {
        (self.x - other.x).hypot(self.y - other.y)
    }

    fn middle(self, other: Self) -> Self {
        Self {
            x: f64::midpoint(self.x, other.x),
            y: f64::midpoint(self.y, other.y),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    /// How wide a seat is.
    pub token: f64,
    /// Clockwise from the top.
    pub places: Vec<Point>,
    pub centre: Point,
    /// Whether each seat has a square for a picture behind it, away from the middle.
    /// Then `places` has the middles of the discs.
    pub pictures: bool,
    /// How wide such a picture is.
    pub picture: f64,
}

/// What letting go of a dragged seat would do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landing {
    /// Swap with the seat at this place, having been dropped on its top.
    Swap(usize),
    /// Move there, after the seat it was dropped on the top of, or between
    /// two. This is the place it will have afterwards.
    Move(usize),
}

const SMALLEST: f64 = 44.0;
/// At most this part of the shorter side, for a single seat.
const LARGEST: f64 = 0.2;
/// How wide a token is next to the distance to its neighbour, and at most
/// next to the circle's radius. As in the app that people know.
const FILL: f64 = 0.79;
const OF_RADIUS: f64 = 0.54;
/// How far above its middle a seat's top starts, in widths. The middle of its
/// disc is below that, so that dropping a seat right onto another swaps them.
const TOP: f64 = 0.25;
/// How far above a seat's middle the middle of its disc is, and how far below
/// it the name ends, in widths. They differ a little with the size.
const DISC: f64 = 0.1;
const NAME: f64 = 0.56;
/// How near the middle of a gap always means the gap, in widths. In crowded
/// circles a name can reach into it.
const GAP: f64 = 0.1;
/// A seat with its name below is this much taller than it is wide.
const TALL: f64 = 1.3;

/// How wide a picture is next to its token. The styles have the same.
const PICTURE: f64 = 1.25;
/// From the middle of a picture to the middle of its token, in pictures. The token
/// lies over the picture's edge.
const OUT: f64 = 0.82;
/// How far apart neighbouring pictures are at least, in pictures. Up to a dozen
/// seats they don't touch; with more they lie a little over each other's edges,
/// like cards in a hand, so that all stay large: a quarter at twenty.
fn squeeze(count: usize) -> f64 {
    let more = count.saturating_sub(12) as f64 / 8.0;
    1.0 - 0.25 * more.min(1.0)
}
/// How wide a picture is at most next to the circle's radius.
const PICTURE_OF_RADIUS: f64 = 0.45;
/// How far a name goes over the edge of its picture, in pixels.
const OVER: f64 = 22.0;
/// Smaller tokens than this can't be read, so there is no place for pictures.
const SMALLEST_WITH_PICTURES: f64 = 40.0;

/// Spreads seats evenly around the largest circle that fits. With pictures they need
/// more space, and go without when there isn't enough.
#[cfg(test)]
pub fn lay_out(count: usize, width: f64, height: f64, pictures: bool) -> Layout {
    lay_out_scaled(count, width, height, pictures, (1.0, 1.0))
}

/// The same, with tokens and pictures this much larger than what fits: larger
/// ones lie over each other, and larger pictures make a smaller circle.
pub fn lay_out_scaled(
    count: usize,
    width: f64,
    height: f64,
    pictures: bool,
    (tokens, pictured): (f64, f64),
) -> Layout {
    let with = pictures.then(|| with_pictures(count, width, height, tokens, pictured));
    with.flatten()
        .unwrap_or_else(|| without_pictures(count, width, height, tokens))
}

fn angle(seat: usize, count: usize) -> f64 {
    seat as f64 / count as f64 * std::f64::consts::TAU
}

fn with_pictures(
    count: usize,
    width: f64,
    height: f64,
    tokens: f64,
    pictured: f64,
) -> Option<Layout> {
    // Everything in proportion to the circle of pictures. Tokens may not touch
    // their neighbours; pictures may lie over a quarter of theirs.
    let mut picture = PICTURE_OF_RADIUS;
    if count > 1 {
        for seat in 0..count {
            let (a, b) = (angle(seat, count), angle(seat + 1, count));
            let across = (a.sin() - b.sin()).abs();
            let down = (a.cos() - b.cos()).abs();
            picture = picture.min(across.max(down) / squeeze(count));
        }
        let half = (std::f64::consts::PI / count as f64).sin();
        picture = picture.min(2.0 * half / (1.05 / PICTURE + 2.0 * OUT * half));
    }
    let usual = picture;
    let picture = usual * pictured;
    let across = (width / 2.0 - 4.0) / (1.0 + picture / 2.0);
    let down = (height / 2.0 - 4.0 - OVER) / (1.0 + picture / 2.0);
    let radius = across.min(down).max(0.0);
    let token = radius * usual / PICTURE;
    if token < SMALLEST_WITH_PICTURES {
        return None;
    }
    let centre = Point {
        x: width / 2.0,
        y: height / 2.0,
    };
    let inner = radius * (1.0 - OUT * picture);
    let places = (0..count).map(|seat| {
        let angle = angle(seat, count);
        Point {
            x: centre.x + inner * angle.sin(),
            y: centre.y - inner * angle.cos(),
        }
    });
    Some(Layout {
        token: token * tokens,
        places: places.collect(),
        centre,
        pictures: true,
        picture: radius * picture,
    })
}

fn without_pictures(count: usize, width: f64, height: f64, tokens: f64) -> Layout {
    let centre = Point {
        x: width / 2.0,
        y: height / 2.0,
    };
    // In proportion to the circle: a larger token makes a smaller circle.
    let most = (width.min(height) * LARGEST).max(SMALLEST);
    let radius_for = |token: f64| ((width - token).min(height - token * TALL) / 2.0 - 4.0).max(0.0);
    let token = if count < 2 {
        most
    } else {
        let per = (2.0 * (std::f64::consts::PI / count as f64).sin() * FILL).min(OF_RADIUS);
        let across = (width / 2.0 - 4.0) / (1.0 + per / 2.0);
        let down = (height / 2.0 - 4.0) / (1.0 + per * TALL / 2.0);
        (across.min(down).max(0.0) * per).max(SMALLEST)
    } * tokens;
    let radius = radius_for(token);
    let places = (0..count)
        .map(|seat| {
            let angle = angle(seat, count);
            Point {
                x: centre.x + radius * angle.sin(),
                y: centre.y - radius * angle.cos(),
            }
        })
        .collect();
    Layout {
        token,
        places,
        centre,
        pictures: false,
        picture: token * PICTURE,
    }
}

impl Layout {
    /// The middle of the picture that belongs to a token here.
    fn picture_of(&self, place: Point) -> Point {
        let away = place.distance(self.centre).max(1.0);
        let out = self.token * PICTURE * OUT / away;
        Point {
            x: place.x + (place.x - self.centre.x) * out,
            y: place.y + (place.y - self.centre.y) * out,
        }
    }

    /// The seat whose picture this is on.
    fn on_picture(&self, at: Point) -> Option<usize> {
        let half = self.token * PICTURE / 2.0;
        self.places.iter().position(|place| {
            let middle = self.picture_of(*place);
            self.pictures && (middle.x - at.x).abs().max((middle.y - at.y).abs()) <= half
        })
    }

    /// What dropping the seat at place `dragged` here would do, if anything.
    pub fn landing(&self, dragged: usize, at: Point) -> Option<Landing> {
        let count = self.places.len();
        let after = |place: usize| Landing::Move(if place < dragged { place + 1 } else { place });
        let nearest = |spots: &mut dyn Iterator<Item = (usize, Point)>| {
            spots.min_by(|(_, a), (_, b)| a.distance(at).total_cmp(&b.distance(at)))
        };
        let mut gaps = (0..count).map(|place| {
            let next = self.places[(place + 1) % count];
            (place, self.places[place].middle(next))
        });
        let (gap, middle) = nearest(&mut gaps)?;
        let picture = self.on_picture(at);
        let from_gap = middle.distance(at) / self.token;
        let (place, spot) = nearest(&mut self.places.iter().copied().enumerate())?;
        let (right, down) = (
            (at.x - spot.x).abs() / self.token,
            (at.y - spot.y) / self.token,
        );
        // The corners around the disc belong to the gaps beside the seat.
        let on_disc = right.hypot(down + DISC) <= 0.5;
        let on_name = right <= 0.5 && (0.0..=NAME).contains(&down);
        let landing = if let Some(place) = picture.filter(|_| !on_disc) {
            Landing::Swap(place)
        } else if from_gap <= GAP {
            after(gap)
        } else if on_disc || on_name {
            if down < -TOP {
                after(place)
            } else {
                Landing::Swap(place)
            }
        } else if from_gap <= 0.8 {
            after(gap)
        } else {
            return None;
        };
        // Not back where it was.
        (!matches!(landing, Landing::Swap(to) | Landing::Move(to) if to == dragged))
            .then_some(landing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOWS: [(f64, f64); 4] = [
        (900.0, 720.0),
        (1500.0, 800.0),
        (700.0, 560.0),
        (375.0, 520.0),
    ];

    #[test]
    fn every_number_of_seats_fits_without_overlapping() {
        for (width, height) in WINDOWS {
            for count in 1..=20 {
                let layout = lay_out(count, width, height, false);
                assert_eq!(layout.places.len(), count);
                let half = layout.token / 2.0;
                for (at, place) in layout.places.iter().enumerate() {
                    assert!(place.x >= half && place.x <= width - half, "{place:?}");
                    assert!(place.y >= half && place.y <= height - half, "{place:?}");
                    for other in &layout.places[at + 1..] {
                        assert!(
                            place.distance(*other) >= layout.token,
                            "{count} seats in {width} by {height}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn pictures_and_tokens_have_space_for_themselves() {
        let mut pictured = 0;
        for (width, height) in WINDOWS {
            for count in 1..=20 {
                let layout = lay_out(count, width, height, true);
                if !layout.pictures {
                    assert_eq!(layout, lay_out(count, width, height, false));
                    continue;
                }
                pictured += 1;
                let picture = layout.token * PICTURE;
                let half = picture / 2.0;
                for (at, place) in layout.places.iter().enumerate() {
                    let own = layout.picture_of(*place);
                    assert!(own.x >= half && own.x <= width - half, "{own:?}");
                    assert!(own.y >= half && own.y <= height - half, "{own:?}");
                    assert_eq!(layout.on_picture(own), Some(at));
                    for other in &layout.places[at + 1..] {
                        assert!(place.distance(*other) >= layout.token);
                        let theirs = layout.picture_of(*other);
                        let apart = (own.x - theirs.x).abs().max((own.y - theirs.y).abs());
                        assert!(
                            apart >= picture * squeeze(count) - 1e-6,
                            "{count} in {width} by {height}"
                        );
                    }
                }
            }
        }
        // A whole group on a computer, and a small one on a phone.
        assert!(pictured > 50, "{pictured}");
        assert!(lay_out(15, 900.0, 720.0, true).pictures);
        assert!(lay_out(7, 375.0, 520.0, true).pictures);
        // Dropping someone on a picture means whoever is in it.
        let layout = lay_out(8, 900.0, 720.0, true);
        let on = layout.picture_of(layout.places[5]);
        assert_eq!(layout.landing(1, on), Some(Landing::Swap(5)));
    }

    #[test]
    fn seats_form_a_true_circle_in_any_window() {
        for (width, height) in WINDOWS {
            let Layout { places, centre, .. } = lay_out(12, width, height, false);
            let radius = places[0].distance(centre);
            for place in places {
                assert!((place.distance(centre) - radius).abs() < 0.01);
            }
        }
    }

    #[test]
    fn seats_go_clockwise_from_the_top() {
        let Layout { places, centre, .. } = lay_out(4, 800.0, 800.0, false);
        assert!(places[0].y < centre.y && (places[0].x - centre.x).abs() < 1.0);
        assert!(places[1].x > centre.x);
        assert!(places[2].y > centre.y);
        assert!(places[3].x < centre.x);
    }

    #[test]
    fn dropping_on_the_top_of_a_seat_moves_after_it() {
        for (width, height) in WINDOWS {
            for count in 3..=20 {
                let layout = lay_out(count, width, height, false);
                let below = |place: usize, widths: f64| Point {
                    y: layout.places[place].y + layout.token * widths,
                    ..layout.places[place]
                };
                let top = |place: usize| below(place, -0.45);
                // On both sides of the circle, up or down.
                let last = count - 1;
                assert_eq!(layout.landing(0, top(last)), Some(Landing::Move(last)));
                assert_eq!(layout.landing(last, top(0)), Some(Landing::Move(1)));
                // The middle of the disc, and the name.
                for widths in [-0.15, 0.0, 0.45] {
                    let swap = Some(Landing::Swap(1));
                    assert_eq!(layout.landing(0, below(1, widths)), swap);
                }
                // It already sits there.
                assert_eq!(layout.landing(1, top(0)), None);
                assert_eq!(layout.landing(1, top(1)), None);
            }
        }
    }

    #[test]
    fn dropping_onto_a_seat_swaps() {
        let layout = lay_out(8, 900.0, 720.0, false);
        assert_eq!(layout.landing(1, layout.places[5]), Some(Landing::Swap(5)));
        assert_eq!(layout.landing(1, layout.places[1]), None);
        assert_eq!(layout.landing(1, layout.centre), None);
    }

    #[test]
    fn dropping_between_seats_moves_there() {
        let layout = lay_out(8, 900.0, 720.0, false);
        let between = |a: usize, b: usize| layout.places[a].middle(layout.places[b]);
        // The seats in order after taking out the dragged one and putting it
        // back at the place given.
        let moved = |dragged: usize, at: Point| {
            let Some(Landing::Move(to)) = layout.landing(dragged, at) else {
                panic!("no move");
            };
            let mut order: Vec<usize> = (0..8).collect();
            let seat = order.remove(dragged);
            order.insert(to, seat);
            order
        };
        assert_eq!(moved(1, between(4, 5)), [0, 2, 3, 4, 1, 5, 6, 7]);
        assert_eq!(moved(6, between(2, 3)), [0, 1, 2, 6, 3, 4, 5, 7]);
        // The gap between the last and first seats.
        assert_eq!(moved(3, between(7, 0)), [0, 1, 2, 4, 5, 6, 7, 3]);
        // The gaps on either side of it are where it already is.
        assert_eq!(layout.landing(3, between(3, 4)), None);
        assert_eq!(layout.landing(3, between(2, 3)), None);
    }

    #[test]
    fn the_middle_of_a_gap_is_never_a_swap() {
        for (width, height) in WINDOWS {
            for count in 4..=20 {
                let layout = lay_out(count, width, height, false);
                for place in 1..count - 1 {
                    let gap = layout.places[place].middle(layout.places[place + 1]);
                    // Between the discs, which are a little higher than the seats.
                    let seen = Point {
                        y: gap.y - layout.token * 0.06,
                        ..gap
                    };
                    assert_eq!(layout.landing(0, gap), Some(Landing::Move(place)));
                    assert_eq!(layout.landing(0, seen), Some(Landing::Move(place)));
                }
            }
        }
    }
}
