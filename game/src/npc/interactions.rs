// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 EnotCoder

// ========================================================================
//  interactions.rs — взаимодействие покупателя с миром
// ========================================================================
//  Содержит методы для проверки и изменения состояния объектов:
//  снятие еды со стеллажа, взятие конфет, проверка существования
//  кассы/стеллажа/конфет, поиск любой кассы и маршрутизация к ней.
// ========================================================================

use super::{ShopperNpc, ShopperState};
use crate::data::map::pathfinding::Node;
use crate::ecs::components::{BusyCassas, BusySpots, FoodStorage, ObjectTag, Transform};
use crate::EcsAdapter;
use specs::Join;
use specs::WorldExt;

impl ShopperNpc {
    pub(crate) fn take_food(&mut self, ecs: &mut EcsAdapter) -> bool {
        let rn = self.rack_pos;
        let taken = {
            let tags = ecs.world.read_storage::<ObjectTag>();
            let transforms = ecs.world.read_storage::<Transform>();
            let mut foods = ecs.world.write_storage::<FoodStorage>();
            let mut taken = false;
            for (tag, transform, food) in (&tags, &transforms, &mut foods).join() {
                if tag.name == "rack"
                    && transform.position[0] as i32 == rn.x
                    && (transform.position[1] as i32 == rn.y
                        || transform.position[1] as i32 == rn.y - 1)
                    && food.food_count > 0
                {
                    food.food_count -= 1;
                    taken = true;
                    break;
                }
            }
            taken
        };
        if taken {
            ecs.update_object_textures();
            self.food_taken = true;
            crate::audio::play("pickup");
        }
        taken
    }

    pub fn despawn(&mut self, ecs: &mut EcsAdapter) {
        ecs.delete_entity(self.entity);
    }

    pub(crate) fn candy_exists(&self, ecs: &EcsAdapter) -> bool {
        let Some(cp) = self.candy_pos else {
            return false;
        };
        let tags = ecs.world.read_storage::<ObjectTag>();
        let transforms = ecs.world.read_storage::<Transform>();
        let foods = ecs.world.read_storage::<FoodStorage>();
        for (tag, transform, food) in (&tags, &transforms, &foods).join() {
            if tag.name == "candies"
                && transform.position[0] as i32 == cp.x
                && transform.position[1] as i32 == cp.y
                && food.food_count > 0
            {
                return true;
            }
        }
        false
    }

    pub(crate) fn take_candy(&mut self, ecs: &mut EcsAdapter) -> bool {
        let Some(cp) = self.candy_pos else {
            return false;
        };
        let taken = {
            let tags = ecs.world.read_storage::<ObjectTag>();
            let transforms = ecs.world.read_storage::<Transform>();
            let mut foods = ecs.world.write_storage::<FoodStorage>();
            let mut taken = false;
            for (tag, transform, food) in (&tags, &transforms, &mut foods).join() {
                if tag.name == "candies"
                    && transform.position[0] as i32 == cp.x
                    && transform.position[1] as i32 == cp.y
                    && food.food_count > 0
                {
                    food.food_count -= 1;
                    taken = true;
                    break;
                }
            }
            taken
        };
        if taken {
            ecs.update_object_textures();
            crate::audio::play("candy");
        }
        taken
    }

    pub(crate) fn cassa_exists(&self, ecs: &EcsAdapter) -> bool {
        let tags = ecs.world.read_storage::<ObjectTag>();
        let transforms = ecs.world.read_storage::<Transform>();
        for (tag, transform) in (&tags, &transforms).join() {
            if tag.name == "cassa"
                && transform.position[0] as i32 == self.cassa_pos.x
                && transform.position[1] as i32 == self.cassa_pos.y
            {
                return true;
            }
        }
        false
    }

    pub(crate) fn rack_exists(&self, ecs: &EcsAdapter) -> bool {
        let tags = ecs.world.read_storage::<ObjectTag>();
        let transforms = ecs.world.read_storage::<Transform>();
        let foods = ecs.world.read_storage::<FoodStorage>();
        for (tag, transform, food) in (&tags, &transforms, &foods).join() {
            if tag.name == "rack"
                && transform.position[0] as i32 == self.rack_pos.x
                && (transform.position[1] as i32 == self.rack_pos.y
                    || transform.position[1] as i32 == self.rack_pos.y - 1)
                && food.food_count > 0
            {
                return true;
            }
        }
        false
    }

    pub(crate) fn find_any_cassa(ecs: &EcsAdapter) -> Option<Node> {
        let tags = ecs.world.read_storage::<ObjectTag>();
        let transforms = ecs.world.read_storage::<Transform>();
        for (tag, transform) in (&tags, &transforms).join() {
            if tag.name == "cassa" {
                return Some(Node::new(
                    transform.position[0] as i32,
                    transform.position[1] as i32,
                ));
            }
        }
        None
    }

    pub(crate) fn reroute_to_cassa(
        &mut self,
        ecs: &mut EcsAdapter,
        walkable: &std::collections::HashSet<Node>,
        cp: Node,
    ) {
        ecs.world
            .write_resource::<BusyCassas>()
            .0
            .remove(&(self.cassa_pos.x, self.cassa_pos.y));
        ecs.world
            .write_resource::<BusyCassas>()
            .0
            .insert((cp.x, cp.y));
        self.cassa_pos = cp;
        if self.start_path(ecs, walkable, cp) {
            self.state = ShopperState::GoingToCassa;
        }
    }

    pub(crate) fn arcade_exists(&self, ecs: &EcsAdapter) -> bool {
        let Some(target) = self.arcade_pos else {
            return false;
        };
        let origin = Node::new(target.x, target.y - 1);
        let tags = ecs.world.read_storage::<ObjectTag>();
        let transforms = ecs.world.read_storage::<Transform>();
        (&tags, &transforms).join().any(|(tag, transform)| {
            tag.name == "arcade_machine"
                && transform.position[0] as i32 == origin.x
                && transform.position[1] as i32 == origin.y
        })
    }

    pub(crate) fn street_ice_cream_exists(&self, ecs: &EcsAdapter) -> bool {
        let Some(target) = self.street_ice_cream_pos else {
            return false;
        };
        let origin = street_ice_cream_origin(target);
        let tags = ecs.world.read_storage::<ObjectTag>();
        let transforms = ecs.world.read_storage::<Transform>();
        (&tags, &transforms).join().any(|(tag, transform)| {
            tag.name == "street_ice_cream"
                && transform.position[0] as i32 == origin.x
                && transform.position[1] as i32 == origin.y
        })
    }

    pub(crate) fn take_street_ice_cream(&mut self, ecs: &mut EcsAdapter) -> bool {
        let Some(target) = self.street_ice_cream_pos else {
            return false;
        };
        let origin = street_ice_cream_origin(target);
        let taken = {
            let tags = ecs.world.read_storage::<ObjectTag>();
            let transforms = ecs.world.read_storage::<Transform>();
            let mut foods = ecs.world.write_storage::<FoodStorage>();
            let mut taken = false;
            for (tag, transform, food) in (&tags, &transforms, &mut foods).join() {
                if tag.name == "street_ice_cream"
                    && transform.position[0] as i32 == origin.x
                    && transform.position[1] as i32 == origin.y
                    && food.food_count > 0
                {
                    food.food_count -= 1;
                    taken = true;
                    break;
                }
            }
            taken
        };
        if taken {
            ecs.update_object_textures();
            crate::audio::play("candy");
        }
        taken
    }

    pub(crate) fn reserve_spot(&mut self, ecs: &mut EcsAdapter, spot: Node) {
        ecs.world
            .write_resource::<BusySpots>()
            .0
            .insert((spot.x, spot.y));
        self.spot = Some(spot);
        self.spot_reserved = true;
    }

    pub(crate) fn release_spot(&mut self, ecs: &mut EcsAdapter) {
        if self.spot_reserved {
            if let Some(spot) = self.spot {
                ecs.world
                    .write_resource::<BusySpots>()
                    .0
                    .remove(&(spot.x, spot.y));
            }
        }
        self.spot = None;
        self.spot_reserved = false;
    }

    pub(crate) fn is_spot_free(&self, ecs: &EcsAdapter, spot: Node) -> bool {
        !ecs
            .world
            .read_resource::<BusySpots>()
            .0
            .contains(&(spot.x, spot.y))
    }
}

fn street_ice_cream_origin(target: Node) -> Node {
    Node::new(target.x - 1, target.y - 2)
}
