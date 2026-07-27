//! Ergonomic geographic types, mirroring `situation_object_locations.proto`.

use crate::error::ConversionError;
use crate::pb;
use typed_builder::TypedBuilder;

/// A WGS84 geographic point, mirroring `pb::GeoPoint`.
///
/// `altitude_m` corresponds to the wire `vertical_distance` +
/// `vertical_distance_reference_code` pair, collapsed into a single
/// optional value referenced to WGS84 (the common case); use
/// [`GeoPoint::with_reference`] if you need a different vertical datum.
#[derive(Debug, Clone, Copy, PartialEq, TypedBuilder)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GeoPoint {
    pub latitude: f64,
    pub longitude: f64,
    #[builder(default, setter(strip_option))]
    pub altitude_m: Option<f64>,
    #[builder(default = pb::VerticalDistanceReferenceCode::Wgs84ReferenceEllipsoid)]
    pub altitude_reference: pb::VerticalDistanceReferenceCode,
    #[builder(default = pb::MeasurementCode::Unspecified)]
    pub measurement_source: pb::MeasurementCode,
}

impl GeoPoint {
    /// Shorthand for a lat/lon pair with no altitude - the common case for a
    /// point coming off a GPS fix with no barometric/INS altitude channel.
    pub fn new(latitude: f64, longitude: f64) -> Self {
        Self {
            latitude,
            longitude,
            altitude_m: None,
            altitude_reference: pb::VerticalDistanceReferenceCode::Wgs84ReferenceEllipsoid,
            measurement_source: pb::MeasurementCode::Unspecified,
        }
    }
}

impl From<GeoPoint> for pb::GeoPoint {
    fn from(p: GeoPoint) -> Self {
        pb::GeoPoint {
            latitude_coordinate: p.latitude,
            longitude_coordinate: p.longitude,
            vertical_distance: p.altitude_m,
            vertical_distance_reference_code: p.altitude_reference as i32,
            measurement_code: p.measurement_source as i32,
        }
    }
}

impl From<pb::GeoPoint> for GeoPoint {
    fn from(p: pb::GeoPoint) -> Self {
        Self {
            latitude: p.latitude_coordinate,
            longitude: p.longitude_coordinate,
            altitude_m: p.vertical_distance,
            altitude_reference: pb::VerticalDistanceReferenceCode::try_from(
                p.vertical_distance_reference_code,
            )
            .unwrap_or(pb::VerticalDistanceReferenceCode::Unspecified),
            measurement_source: pb::MeasurementCode::try_from(p.measurement_code)
                .unwrap_or(pb::MeasurementCode::Unspecified),
        }
    }
}

/// A domain-friendly mirror of the `SymbolLocation` oneof.
///
/// Only the point/line/polygon/multipoint variants carry a fully-typed
/// payload here; the remaining wire variants (`Fan`, `Corridor`,
/// `RouteLocation`, `SketchLocation`) round-trip through their raw `pb`
/// representation via [`Location::Other`] so nothing is silently dropped -
/// promote one to a first-class variant here if your use case needs to
/// construct or inspect it directly.
#[derive(Debug, Clone, PartialEq)]
pub enum Location {
    Point {
        name: Option<String>,
        point: GeoPoint,
        /// Course over ground in degrees, if the object is moving.
        course_deg: Option<f64>,
        /// Speed in m/s, if the object is moving.
        speed_mps: Option<f64>,
    },
    Line {
        name: Option<String>,
        points: Vec<GeoPoint>,
    },
    Polygon {
        name: Option<String>,
        points: Vec<GeoPoint>,
    },
    Multipoint {
        name: Option<String>,
        points: Vec<GeoPoint>,
    },
    Ellipse {
        name: Option<String>,
        center: GeoPoint,
        first_conjugate_diameter: GeoPoint,
        second_conjugate_diameter: GeoPoint,
    },
    /// Any wire variant not (yet) promoted to a dedicated case above.
    Other(pb::symbol_location::Location),
}

impl From<Location> for pb::SymbolLocation {
    fn from(loc: Location) -> Self {
        use pb::symbol_location::Location as W;
        let wire = match loc {
            Location::Point {
                name,
                point,
                course_deg,
                speed_mps,
            } => W::Point(pb::Point {
                name,
                location_time: None,
                geo_point: Some(point.into()),
                course: course_deg,
                speed: speed_mps,
            }),
            Location::Line { name, points } => W::Line(pb::Line {
                name,
                location_time: None,
                points: points.into_iter().map(Into::into).collect(),
            }),
            Location::Polygon { name, points } => W::Polygon(pb::Polygon {
                name,
                location_time: None,
                points: points.into_iter().map(Into::into).collect(),
            }),
            Location::Multipoint { name, points } => W::Multipoint(pb::Multipoint {
                name,
                location_time: None,
                points: points.into_iter().map(Into::into).collect(),
            }),
            Location::Ellipse {
                name,
                center,
                first_conjugate_diameter,
                second_conjugate_diameter,
            } => W::Ellipse(pb::Ellipse {
                name,
                location_time: None,
                center_point: Some(center.into()),
                first_conjugate_diameter_point: Some(first_conjugate_diameter.into()),
                second_conjugate_diameter_point: Some(second_conjugate_diameter.into()),
            }),
            Location::Other(wire) => wire,
        };
        pb::SymbolLocation { location: Some(wire) }
    }
}

impl TryFrom<pb::SymbolLocation> for Location {
    type Error = ConversionError;

    fn try_from(loc: pb::SymbolLocation) -> Result<Self, Self::Error> {
        use pb::symbol_location::Location as W;
        let wire = loc
            .location
            .ok_or(ConversionError::MissingField("SymbolLocation.location"))?;
        Ok(match wire {
            W::Point(p) => Location::Point {
                name: p.name,
                point: p
                    .geo_point
                    .map(Into::into)
                    .ok_or(ConversionError::MissingField("Point.geo_point"))?,
                course_deg: p.course,
                speed_mps: p.speed,
            },
            W::Line(l) => Location::Line {
                name: l.name,
                points: l.points.into_iter().map(Into::into).collect(),
            },
            W::Polygon(p) => Location::Polygon {
                name: p.name,
                points: p.points.into_iter().map(Into::into).collect(),
            },
            W::Multipoint(m) => Location::Multipoint {
                name: m.name,
                points: m.points.into_iter().map(Into::into).collect(),
            },
            W::Ellipse(e) => Location::Ellipse {
                name: e.name,
                center: e
                    .center_point
                    .map(Into::into)
                    .ok_or(ConversionError::MissingField("Ellipse.center_point"))?,
                first_conjugate_diameter: e
                    .first_conjugate_diameter_point
                    .map(Into::into)
                    .ok_or(ConversionError::MissingField(
                        "Ellipse.first_conjugate_diameter_point",
                    ))?,
                second_conjugate_diameter: e
                    .second_conjugate_diameter_point
                    .map(Into::into)
                    .ok_or(ConversionError::MissingField(
                        "Ellipse.second_conjugate_diameter_point",
                    ))?,
            },
            other => Location::Other(other),
        })
    }
}
