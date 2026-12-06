//! Typed component access, including parent traversal without infinite cycles.
use crate::scene::*;

pub trait Component: Sized {
    fn get(entity: &SceneEntity) -> Option<&Self>;
    fn get_mut(entity: &mut SceneEntity) -> Option<&mut Self>;
}
macro_rules! optional_component {
    ($($component:ty => $field:ident),+ $(,)?) => { $(
        impl Component for $component {
            fn get(entity: &SceneEntity) -> Option<&Self> { entity.$field.as_ref() }
            fn get_mut(entity: &mut SceneEntity) -> Option<&mut Self> { entity.$field.as_mut() }
        }
    )+ };
}
optional_component!(
    MeshRenderer => mesh, Collider => collider, Camera => camera, Living => living,
    AudioSource => audio, FootstepEmitter => footsteps, NavigationAgent => navigation,
    Joint => joint, Animator => animator, Ragdoll => ragdoll, LightingSource => lighting,
    RigidBody => rigid_body, CharacterController => character_controller, PlayerInput => player_input,
    ScreenText => ui_text,
    BoneSocket => bone_socket,
    crate::destruction::Destructible => destructible,
);
impl Component for Transform {
    fn get(entity: &SceneEntity) -> Option<&Self> {
        Some(&entity.transform)
    }
    fn get_mut(entity: &mut SceneEntity) -> Option<&mut Self> {
        Some(&mut entity.transform)
    }
}
impl Scene {
    pub fn component<T: Component>(&self, entity: EntityId) -> Option<&T> {
        T::get(self.entity(entity)?)
    }
    pub fn component_mut<T: Component>(&mut self, entity: EntityId) -> Option<&mut T> {
        T::get_mut(self.entities.iter_mut().find(|e| e.id == entity)?)
    }
    pub fn parent_component<T: Component>(&self, entity: EntityId) -> Option<(EntityId, &T)> {
        let mut parent = self.entity(entity)?.parent;
        for _ in 0..self.entities.len() {
            let id = parent?;
            let entity = self.entity(id)?;
            if let Some(component) = T::get(entity) {
                return Some((id, component));
            }
            parent = entity.parent;
        }
        None
    }
    pub fn invoke<T: Component, R>(
        &mut self,
        entity: EntityId,
        method: impl FnOnce(&mut T) -> R,
    ) -> Option<R> {
        Some(method(self.component_mut::<T>(entity)?))
    }
    pub fn invoke_parent<T: Component, R>(
        &mut self,
        entity: EntityId,
        method: impl FnOnce(&mut T) -> R,
    ) -> Option<R> {
        let id = self.parent_component::<T>(entity)?.0;
        self.invoke::<T, R>(id, method)
    }
}

/// Custom classes decide how their typed state maps to the project's scene data.
pub trait GameClass: Sized {
    fn read(entity: &SceneEntity) -> Option<Self>;
    fn write(self, entity: &mut SceneEntity);
}
impl Scene {
    pub fn invoke_class<T: GameClass, R>(
        &mut self,
        entity: EntityId,
        method: impl FnOnce(&mut T, &mut Scene) -> R,
    ) -> Option<R> {
        let mut class = T::read(self.entity(entity)?)?;
        let result = method(&mut class, self);
        class.write(self.entities.iter_mut().find(|e| e.id == entity)?);
        Some(result)
    }
    pub fn invoke_parent_class<T: GameClass, R>(
        &mut self,
        entity: EntityId,
        method: impl FnOnce(&mut T, &mut Scene) -> R,
    ) -> Option<R> {
        let mut parent = self.entity(entity)?.parent;
        for _ in 0..self.entities.len() {
            let id = parent?;
            let entity = self.entity(id)?;
            if T::read(entity).is_some() {
                return self.invoke_class::<T, R>(id, method);
            }
            parent = entity.parent;
        }
        None
    }
}
