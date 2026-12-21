use bevy::prelude::{Asset, Resource, TypePath, World, warn};
use leafwing_manifest::manifest::{Manifest, ManifestFormat};
use serde::{Deserialize, Serialize};
use simulation::{Definitions, Id, Skill, SkillEffect, TargetShape};

#[derive(Debug, Resource)]
pub struct SkillManifest {
    pub definitions: Definitions<Skill>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct RawSkill {
    name: String,
    description: String,
    ap_cost: u8,
    min_range: u8,
    max_range: u8,
    can_target_enemies: bool,
    can_target_allies: bool,
    can_target_self: bool,
    target_shape: TargetShape,
    effects: Vec<RawSkillEffect>,
}

/// A [SkillEffect] as written in `skills.ron`.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub enum RawSkillEffect {
    Damage {
        percent: u16,
    },
    ApplyStatusEffect {
        /// Name of the status effect in `status_effects.ron`.
        status_effect: String,
        /// Turns of the unit hit, or `None` for no limit.
        duration: Option<u8>,
    },
}

impl From<RawSkillEffect> for SkillEffect {
    fn from(raw: RawSkillEffect) -> Self {
        match raw {
            RawSkillEffect::Damage { percent } => Self::Damage { percent },
            RawSkillEffect::ApplyStatusEffect {
                status_effect,
                duration,
            } => Self::ApplyStatusEffect {
                status_effect: Id::from_name(&status_effect),
                duration,
            },
        }
    }
}

#[derive(Debug, Asset, TypePath, Serialize, Deserialize, PartialEq)]
pub struct RawSkillManifest {
    items: Vec<RawSkill>,
}

impl Manifest for SkillManifest {
    type RawManifest = RawSkillManifest;
    type RawItem = RawSkill;
    type Item = Skill;
    type ConversionError = std::convert::Infallible;

    const FORMAT: ManifestFormat = ManifestFormat::Ron;

    fn from_raw_manifest(
        raw_manifest: Self::RawManifest,
        _world: &mut World,
    ) -> Result<Self, Self::ConversionError> {
        let definitions = raw_manifest
            .items
            .into_iter()
            .map(|raw| {
                warn_about_shape(&raw);
                let id = Id::from_name(&raw.name);
                let definition = Skill {
                    name: raw.name,
                    description: raw.description,
                    ap_cost: raw.ap_cost,
                    min_range: raw.min_range,
                    max_range: raw.max_range,
                    can_target_enemies: raw.can_target_enemies,
                    can_target_allies: raw.can_target_allies,
                    can_target_self: raw.can_target_self,
                    target_shape: raw.target_shape,
                    effects: raw.effects.into_iter().map(SkillEffect::from).collect(),
                };
                (id, definition)
            })
            .collect();

        Ok(Self { definitions })
    }

    fn get(&self, id: leafwing_manifest::identifier::Id<Self::Item>) -> Option<&Self::Item> {
        self.definitions.get(Id::from_raw(id.raw()))
    }
}

/// Logs a warning if `raw`'s target shape is a circle of radius 0, which covers only its center.
fn warn_about_shape(raw: &RawSkill) {
    if let TargetShape::Circle { radius: 0, .. } = raw.target_shape {
        warn!(
            "Skill {} has a circle of radius 0 as its target shape, which only covers the target tile",
            raw.name
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{RawSkill, RawSkillManifest, SkillManifest};
    use bevy::log::tracing::field::{Field, Visit};
    use bevy::log::tracing::{Event, Level, Subscriber, subscriber};
    use bevy::log::tracing_subscriber::Registry;
    use bevy::log::tracing_subscriber::layer::{Context, Layer, SubscriberExt};
    use bevy::prelude::World;
    use leafwing_manifest::manifest::Manifest;
    use simulation::TargetShape;
    use std::fmt::Debug;
    use std::sync::{Arc, Mutex};

    /// Collects the messages of every warning logged.
    #[derive(Clone, Default)]
    struct Warnings(Arc<Mutex<Vec<String>>>);

    impl<S: Subscriber> Layer<S> for Warnings {
        fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
            if *event.metadata().level() == Level::WARN {
                let mut message = Message(String::new());
                event.record(&mut message);
                self.0.lock().unwrap().push(message.0);
            }
        }
    }

    struct Message(String);

    impl Visit for Message {
        fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
            if field.name() == "message" {
                self.0 = format!("{value:?}");
            }
        }
    }

    fn raw_skill(target_shape: TargetShape) -> RawSkill {
        RawSkill {
            name: "Pop".to_string(),
            description: String::new(),
            ap_cost: 2,
            min_range: 1,
            max_range: 3,
            can_target_enemies: true,
            can_target_allies: false,
            can_target_self: false,
            target_shape,
            effects: vec![super::RawSkillEffect::Damage { percent: 100 }],
        }
    }

    /// The warnings logged while converting a manifest holding a skill with `target_shape`.
    fn warnings_parsing(target_shape: TargetShape) -> Vec<String> {
        let warnings = Warnings::default();
        let raw = RawSkillManifest {
            items: vec![raw_skill(target_shape)],
        };
        subscriber::with_default(Registry::default().with(warnings.clone()), || {
            SkillManifest::from_raw_manifest(raw, &mut World::new()).unwrap();
        });
        warnings.0.lock().unwrap().clone()
    }

    #[test]
    fn a_circle_of_radius_0_logs_a_warning_while_parsing() {
        let warnings = warnings_parsing(TargetShape::Circle {
            radius: 0,
            falloff_percent: 33,
        });

        assert_eq!(1, warnings.len());
        assert!(warnings[0].contains("Pop"), "{warnings:?}");
    }

    #[test]
    fn other_target_shapes_log_no_warning_while_parsing() {
        assert!(warnings_parsing(TargetShape::Tile).is_empty());
        assert!(
            warnings_parsing(TargetShape::Circle {
                radius: 1,
                falloff_percent: 33,
            })
            .is_empty()
        );
    }
}
