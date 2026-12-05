#![cfg_attr(not(feature = "std"), no_std)]

pub mod bindings;
pub mod color;
pub mod elements;
pub mod errors;
pub mod id;
pub mod layout;
pub mod math;
pub mod render_commands;
pub mod text;

pub mod renderers;

use core::marker::PhantomData;

pub use crate::bindings::*;
use errors::Error;
use id::Id;
use math::{BoundingBox, Dimensions, Vector2};
use render_commands::RenderCommand;

pub use color::Color;

#[cfg(feature = "std")]
use text::TextConfig;

use text::TextElementConfig;

pub(crate) fn clay_string(value: &str, is_statically_allocated: bool) -> Clay_String {
    assert!(
        i32::try_from(value.len()).is_ok(),
        "Clay strings cannot exceed i32::MAX bytes"
    );
    Clay_String {
        isStaticallyAllocated: is_statically_allocated,
        length: value.len() as _,
        chars: value.as_ptr().cast(),
    }
}
#[derive(Copy, Clone)]
pub struct Declaration<'render, ImageElementData: 'render, CustomElementData: 'render> {
    id: Option<Id>,
    inner: Clay_ElementDeclaration,
    _phantom: PhantomData<(&'render CustomElementData, &'render ImageElementData)>,
}

impl<'render, ImageElementData: 'render, CustomElementData: 'render>
    Declaration<'render, ImageElementData, CustomElementData>
{
    #[inline]
    pub fn new() -> Self {
        Self {
            id: None,
            inner: unsafe { core::mem::zeroed() },
            _phantom: PhantomData,
        }
    }

    #[inline]
    pub fn background_color(&mut self, color: Color) -> &mut Self {
        self.inner.backgroundColor = color.into();
        self
    }

    /// Sets aspect ratio for image elements.
    #[inline]
    pub fn aspect_ratio(&mut self, aspect_ratio: f32) -> &mut Self {
        self.inner.aspectRatio.aspectRatio = aspect_ratio;
        self
    }

    #[inline]
    pub fn clip(&mut self, horizontal: bool, vertical: bool, child_offset: Vector2) -> &mut Self {
        self.inner.clip.horizontal = horizontal;
        self.inner.clip.vertical = vertical;
        self.inner.clip.childOffset = child_offset.into();
        self
    }

    #[inline]
    pub fn id(&mut self, id: Id) -> &mut Self {
        self.id = Some(id);
        self
    }

    #[inline]
    pub fn custom_element(&mut self, data: &'render CustomElementData) -> &mut Self {
        self.inner.custom.customData = data as *const CustomElementData as _;
        self
    }

    #[inline]
    pub fn layout(
        &mut self,
    ) -> layout::LayoutBuilder<'_, 'render, ImageElementData, CustomElementData> {
        layout::LayoutBuilder::new(self)
    }

    #[inline]
    pub fn image(
        &mut self,
    ) -> elements::ImageBuilder<'_, 'render, ImageElementData, CustomElementData> {
        elements::ImageBuilder::new(self)
    }

    #[inline]
    pub fn floating(
        &mut self,
    ) -> elements::FloatingBuilder<'_, 'render, ImageElementData, CustomElementData> {
        elements::FloatingBuilder::new(self)
    }

    #[inline]
    pub fn border(
        &mut self,
    ) -> elements::BorderBuilder<'_, 'render, ImageElementData, CustomElementData> {
        elements::BorderBuilder::new(self)
    }

    #[inline]
    pub fn corner_radius(
        &mut self,
    ) -> elements::CornerRadiusBuilder<'_, 'render, ImageElementData, CustomElementData> {
        elements::CornerRadiusBuilder::new(self)
    }
}

impl<ImageElementData, CustomElementData> Default
    for Declaration<'_, ImageElementData, CustomElementData>
{
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "std")]
unsafe extern "C" fn measure_text_trampoline_user_data<F, T>(
    text_slice: Clay_StringSlice,
    config: *mut Clay_TextElementConfig,
    user_data: *mut core::ffi::c_void,
) -> Clay_Dimensions
where
    F: Fn(&str, &TextConfig, &mut T) -> Dimensions,
{
    let text = core::str::from_utf8_unchecked(core::slice::from_raw_parts(
        text_slice.chars as *const u8,
        text_slice.length as _,
    ));

    let closure_and_data: &mut (F, T) = &mut *(user_data as *mut (F, T));
    let text_config = TextConfig::from(*config);
    let (callback, data) = closure_and_data;
    callback(text, &text_config, data).into()
}

#[cfg(feature = "std")]
unsafe extern "C" fn measure_text_trampoline<F>(
    text_slice: Clay_StringSlice,
    config: *mut Clay_TextElementConfig,
    user_data: *mut core::ffi::c_void,
) -> Clay_Dimensions
where
    F: Fn(&str, &TextConfig) -> Dimensions,
{
    let text = core::str::from_utf8_unchecked(core::slice::from_raw_parts(
        text_slice.chars as *const u8,
        text_slice.length as _,
    ));

    let tuple = &*(user_data as *const (F, usize));
    let text_config = TextConfig::from(*config);
    (tuple.0)(text, &text_config).into()
}

unsafe extern "C" fn error_handler(error_data: Clay_ErrorData) {
    let error = unsafe { Error::from_clay(error_data) };
    panic!("Clay Error: (type: {:?}) {}", error.type_, error.text);
}

#[cfg(feature = "std")]
struct TextMeasureCallback {
    ptr: *mut core::ffi::c_void,
    destroy: unsafe fn(*mut core::ffi::c_void),
}

#[cfg(feature = "std")]
unsafe fn destroy_box<T>(ptr: *mut core::ffi::c_void) {
    unsafe {
        drop(Box::from_raw(ptr.cast::<T>()));
    }
}

#[cfg(feature = "std")]
impl Drop for TextMeasureCallback {
    fn drop(&mut self) {
        unsafe {
            (self.destroy)(self.ptr);
        }
    }
}

#[allow(dead_code)]
pub struct Clay {
    /// Memory used internally by clay
    #[cfg(feature = "std")]
    _memory: Vec<u8>,
    context: *mut Clay_Context,
    /// Memory used internally by clay. The caller is responsible for managing this memory in
    /// no_std case.
    #[cfg(not(feature = "std"))]
    _memory: *const core::ffi::c_void,
    /// Owns the callback payload with its original type's destructor and layout.
    #[cfg(feature = "std")]
    text_measure_callback: Option<TextMeasureCallback>,
    /// Owns dynamic text until the corresponding render commands are consumed.
    #[cfg(feature = "std")]
    layout_text: core::cell::RefCell<Vec<Box<str>>>,
}

pub struct ClayLayoutScope<'clay, 'render, ImageElementData, CustomElementData> {
    clay: &'clay Clay,
    _phantom: core::marker::PhantomData<(&'render ImageElementData, &'render CustomElementData)>,
    dropped: bool,
}

pub struct RenderCommands<'clay, 'render, ImageElementData, CustomElementData> {
    commands: core::slice::Iter<'render, Clay_RenderCommand>,
    _clay: PhantomData<&'clay Clay>,
    _render: PhantomData<(&'render ImageElementData, &'render CustomElementData)>,
}

struct CloseElement(*mut Clay_Context);

impl Drop for CloseElement {
    fn drop(&mut self) {
        unsafe {
            Clay_SetCurrentContext(self.0);
            Clay__CloseElement();
        }
    }
}

impl<'clay, 'render, ImageElementData: 'render, CustomElementData: 'render> Iterator
    for RenderCommands<'clay, 'render, ImageElementData, CustomElementData>
{
    type Item = RenderCommand<'render, ImageElementData, CustomElementData>;

    fn next(&mut self) -> Option<Self::Item> {
        self.commands
            .next()
            .map(|command| unsafe { RenderCommand::from_clay_render_command(*command) })
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.commands.size_hint()
    }
}

impl<ImageElementData, CustomElementData> ExactSizeIterator
    for RenderCommands<'_, '_, ImageElementData, CustomElementData>
{
}

impl<'render, 'clay: 'render, ImageElementData: 'render, CustomElementData: 'render>
    ClayLayoutScope<'clay, 'render, ImageElementData, CustomElementData>
{
    /// Create an element, passing its config and a function to add childrens
    pub fn with<
        F: FnOnce(&mut ClayLayoutScope<'clay, 'render, ImageElementData, CustomElementData>),
    >(
        &mut self,
        declaration: &Declaration<'render, ImageElementData, CustomElementData>,
        f: F,
    ) {
        unsafe {
            Clay_SetCurrentContext(self.clay.context);
            if let Some(id) = declaration.id {
                Clay__OpenElementWithId(id.id);
            } else {
                Clay__OpenElement();
            }
            Clay__ConfigureOpenElement(declaration.inner);
        }
        let close = CloseElement(self.clay.context);
        f(self);
        drop(close);
    }

    pub fn with_styling<
        G: FnOnce(
            &ClayLayoutScope<'clay, 'render, ImageElementData, CustomElementData>,
        ) -> Declaration<'render, ImageElementData, CustomElementData>,
        F: FnOnce(&ClayLayoutScope<'clay, 'render, ImageElementData, CustomElementData>),
    >(
        &self,
        g: G,
        f: F,
    ) {
        unsafe {
            Clay_SetCurrentContext(self.clay.context);
        }

        let declaration = g(self);

        unsafe {
            Clay_SetCurrentContext(self.clay.context);
            if let Some(id) = declaration.id {
                Clay__OpenElementWithId(id.id);
            } else {
                Clay__OpenElement();
            }
            Clay__ConfigureOpenElement(declaration.inner);
        }
        let close = CloseElement(self.clay.context);
        f(self);
        drop(close);
    }

    pub fn end(&mut self) -> RenderCommands<'clay, 'render, ImageElementData, CustomElementData> {
        let array = unsafe {
            Clay_SetCurrentContext(self.clay.context);
            Clay_EndLayout()
        };
        self.dropped = true;
        let slice = unsafe { core::slice::from_raw_parts(array.internalArray, array.length as _) };
        RenderCommands {
            commands: slice.iter(),
            _clay: PhantomData,
            _render: PhantomData,
        }
    }

    /// Adds dynamic text and owns a copy through rendering.
    #[cfg(feature = "std")]
    pub fn text(&self, text: &str, config: TextElementConfig) {
        self.text_owned(text.into(), config);
    }

    /// Adds owned dynamic text without an extra string copy.
    #[cfg(feature = "std")]
    pub fn text_owned(&self, text: Box<str>, config: TextElementConfig) {
        let clay_string = {
            let mut strings = self.clay.layout_text.borrow_mut();
            strings.push(text);
            let text = strings.last().expect("the inserted text must be present");
            clay_string(text, false)
        };
        unsafe {
            Clay_SetCurrentContext(self.clay.context);
            Clay__OpenTextElement(clay_string, config.store())
        };
    }

    /// Adds a string literal without copying it.
    pub fn text_literal(&self, text: &'static str, config: TextElementConfig) {
        let clay_string = clay_string(text, true);
        unsafe {
            Clay_SetCurrentContext(self.clay.context);
            Clay__OpenTextElement(clay_string, config.store())
        };
    }

    /// Adds text whose storage the no-std caller keeps alive through rendering.
    #[cfg(not(feature = "std"))]
    pub fn text(&self, text: &'render str, config: TextElementConfig) {
        unsafe {
            Clay_SetCurrentContext(self.clay.context);
            Clay__OpenTextElement(clay_string(text, false), config.store())
        };
    }

    pub fn hovered(&self) -> bool {
        unsafe {
            Clay_SetCurrentContext(self.clay.context);
            Clay_Hovered()
        }
    }

    pub fn scroll_offset(&self) -> Vector2 {
        unsafe {
            Clay_SetCurrentContext(self.clay.context);
            Clay_GetScrollOffset().into()
        }
    }
}

impl<'clay, 'render, ImageElementData, CustomElementData> core::ops::Deref
    for ClayLayoutScope<'clay, 'render, ImageElementData, CustomElementData>
{
    type Target = Clay;

    fn deref(&self) -> &Self::Target {
        self.clay
    }
}

impl<ImageElementData, CustomElementData> Drop
    for ClayLayoutScope<'_, '_, ImageElementData, CustomElementData>
{
    fn drop(&mut self) {
        if !self.dropped {
            unsafe {
                Clay_SetCurrentContext(self.clay.context);
                Clay_EndLayout();
            }
        }
    }
}

impl Clay {
    pub fn begin<'render, ImageElementData: 'render, CustomElementData: 'render>(
        &mut self,
    ) -> ClayLayoutScope<'_, 'render, ImageElementData, CustomElementData> {
        #[cfg(feature = "std")]
        self.layout_text.get_mut().clear();
        unsafe {
            Clay_SetCurrentContext(self.context);
            Clay_BeginLayout();
        }
        ClayLayoutScope {
            clay: self,
            _phantom: core::marker::PhantomData,
            dropped: false,
        }
    }

    #[cfg(feature = "std")]
    pub fn new(dimensions: Dimensions) -> Self {
        let memory_size = Self::required_memory_size();
        let mut memory = vec![0; memory_size];
        let context;

        unsafe {
            let arena =
                Clay_CreateArenaWithCapacityAndMemory(memory_size as _, memory.as_mut_ptr().cast());

            context = Clay_Initialize(
                arena,
                dimensions.into(),
                Clay_ErrorHandler {
                    errorHandlerFunction: Some(error_handler),
                    userData: std::ptr::null_mut(),
                },
            );
        }
        assert!(!context.is_null(), "Clay failed to initialize its arena");

        Self {
            _memory: memory,
            context,
            text_measure_callback: None,
            layout_text: core::cell::RefCell::new(Vec::new()),
        }
    }

    /// Generates a unique ID based on the given `label`.
    ///
    /// This ID is global and must be unique across the entire scope.
    #[inline]
    pub fn id(&self, label: &'static str) -> id::Id {
        id::Id::new(label)
    }

    /// Generates a unique indexed ID based on the given `label` and `index`.
    ///
    /// This is useful when multiple elements share the same label but need distinct IDs.
    #[inline]
    pub fn id_index(&self, label: &'static str, index: u32) -> id::Id {
        id::Id::new_index(label, index)
    }

    /// Generates a locally unique ID based on the given `label`.
    ///
    /// The ID is unique within a specific local scope but not globally.
    #[inline]
    pub fn id_local(&self, label: &'static str) -> id::Id {
        unsafe { Clay_SetCurrentContext(self.context) };
        id::Id::new_index_local(label, 0)
    }

    /// Generates a locally unique indexed ID based on the given `label` and `index`.
    ///
    /// This is useful for differentiating elements within a local scope while keeping their labels consistent.
    #[inline]
    pub fn id_index_local(&self, label: &'static str, index: u32) -> id::Id {
        unsafe { Clay_SetCurrentContext(self.context) };
        id::Id::new_index_local(label, index)
    }

    pub fn pointer_over(&self, cfg: Id) -> bool {
        unsafe {
            Clay_SetCurrentContext(self.context);
            Clay_PointerOver(cfg.id)
        }
    }

    #[cfg(not(feature = "std"))]
    /// # Safety
    /// `memory` must point to a uniquely borrowed, writable allocation of at least
    /// [`Clay::required_memory_size`] bytes that remains valid until this `Clay` is dropped.
    pub unsafe fn new_with_memory(dimensions: Dimensions, memory: *mut core::ffi::c_void) -> Self {
        let memory_size = Self::required_memory_size();
        let arena = Clay_CreateArenaWithCapacityAndMemory(memory_size as _, memory);

        let context = Clay_Initialize(
            arena,
            dimensions.into(),
            Clay_ErrorHandler {
                errorHandlerFunction: Some(error_handler),
                userData: core::ptr::null_mut(),
            },
        );
        assert!(!context.is_null(), "Clay failed to initialize its arena");

        Self {
            _memory: memory,
            context,
        }
    }

    /// Wrapper for `Clay_MinMemorySize`, returns the minimum required memory by clay
    pub fn required_memory_size() -> usize {
        unsafe { Clay_MinMemorySize() as usize }
    }

    /// Set the callback for text measurement with user data
    #[cfg(feature = "std")]
    pub fn set_measure_text_function_user_data<F, T>(&mut self, userdata: T, callback: F)
    where
        F: Fn(&str, &TextConfig, &mut T) -> Dimensions + 'static,
        T: 'static,
    {
        // Box the callback and userdata together
        let boxed = Box::new((callback, userdata));

        // Get a raw pointer to the boxed data
        let user_data_ptr = Box::into_raw(boxed) as _;

        // Register the callback with the external C function
        unsafe {
            Clay_SetCurrentContext(self.context);
            self.set_measure_text_function_unsafe(
                measure_text_trampoline_user_data::<F, T>,
                user_data_ptr,
            );
        }

        // C now uses the new payload, so replacing the owner can release the old one.
        self.text_measure_callback = Some(TextMeasureCallback {
            ptr: user_data_ptr,
            destroy: destroy_box::<(F, T)>,
        });
    }

    /// Set the callback for text measurement
    #[cfg(feature = "std")]
    pub fn set_measure_text_function<F>(&mut self, callback: F)
    where
        F: Fn(&str, &TextConfig) -> Dimensions + 'static,
    {
        // Box the callback and userdata together
        // Tuple here is to prevent Rust ZST optimization from breaking getting a raw pointer
        let boxed = Box::new((callback, 0usize));

        // Get a raw pointer to the boxed data
        let user_data_ptr = Box::into_raw(boxed) as *mut core::ffi::c_void;

        // Register the callback with the external C function
        unsafe {
            Clay_SetCurrentContext(self.context);
            self.set_measure_text_function_unsafe(measure_text_trampoline::<F>, user_data_ptr);
        }

        // C now uses the new payload, so replacing the owner can release the old one.
        self.text_measure_callback = Some(TextMeasureCallback {
            ptr: user_data_ptr,
            destroy: destroy_box::<(F, usize)>,
        });
    }

    /// Set the callback for text measurement with user data.
    /// # Safety
    /// This function is unsafe because it sets a callback function without any error checking
    pub unsafe fn set_measure_text_function_unsafe(
        &mut self,
        callback: unsafe extern "C" fn(
            Clay_StringSlice,
            *mut Clay_TextElementConfig,
            *mut core::ffi::c_void,
        ) -> Clay_Dimensions,
        user_data: *mut core::ffi::c_void,
    ) {
        unsafe {
            Clay_SetCurrentContext(self.context);
            Clay_SetMeasureTextFunction(Some(callback), user_data);
        }
        // The raw callback has replaced any Rust-owned callback in C.
        #[cfg(feature = "std")]
        drop(self.text_measure_callback.take());
    }

    /// Changes Clay's element capacity setting.
    ///
    /// # Safety
    /// Increasing this after initialization can exceed the existing arena. The caller must
    /// reinitialize Clay with an arena sized for the new capacity before beginning another layout.
    pub unsafe fn max_element_count(&mut self, max_element_count: u32) {
        unsafe {
            Clay_SetCurrentContext(self.context);
            Clay_SetMaxElementCount(max_element_count as _);
        }
    }
    /// Changes the capacity setting for Clay's text measurement cache.
    ///
    /// # Safety
    /// Increasing this after initialization can exceed the existing arena. The caller must
    /// reinitialize Clay with an arena sized for the new capacity before beginning another layout.
    pub unsafe fn max_measure_text_cache_word_count(&self, count: u32) {
        unsafe {
            Clay_SetCurrentContext(self.context);
            Clay_SetMaxMeasureTextCacheWordCount(count as _);
        }
    }

    /// Enables or disables the debug mode of clay
    pub fn set_debug_mode(&self, enable: bool) {
        unsafe {
            Clay_SetCurrentContext(self.context);
            Clay_SetDebugModeEnabled(enable);
        }
    }

    /// Sets the dimensions of the global layout, use if, for example the window size you render to
    /// changed
    pub fn set_layout_dimensions(&self, dimensions: Dimensions) {
        unsafe {
            Clay_SetCurrentContext(self.context);
            Clay_SetLayoutDimensions(dimensions.into());
        }
    }
    /// Updates the state of the pointer for clay. Used to update scroll containers and for
    /// interactions functions
    pub fn pointer_state(&self, position: Vector2, is_down: bool) {
        unsafe {
            Clay_SetCurrentContext(self.context);
            Clay_SetPointerState(position.into(), is_down);
        }
    }
    pub fn update_scroll_containers(
        &self,
        drag_scrolling_enabled: bool,
        scroll_delta: Vector2,
        delta_time: f32,
    ) {
        unsafe {
            Clay_SetCurrentContext(self.context);
            Clay_UpdateScrollContainers(drag_scrolling_enabled, scroll_delta.into(), delta_time);
        }
    }

    /// Returns if the current element you are creating is hovered
    pub fn hovered(&self) -> bool {
        unsafe {
            Clay_SetCurrentContext(self.context);
            Clay_Hovered()
        }
    }

    fn element_data(&self, id: Id) -> Clay_ElementData {
        unsafe {
            Clay_SetCurrentContext(self.context);
            Clay_GetElementData(id.id)
        }
    }

    pub fn bounding_box(&self, id: Id) -> Option<BoundingBox> {
        let element_data = self.element_data(id);

        if element_data.found {
            Some(element_data.boundingBox.into())
        } else {
            None
        }
    }
    pub fn scroll_container_data(&self, id: Id) -> Option<Clay_ScrollContainerData> {
        unsafe {
            Clay_SetCurrentContext(self.context);
            let scroll_container_data = Clay_GetScrollContainerData(id.id);

            if scroll_container_data.found {
                Some(scroll_container_data)
            } else {
                None
            }
        }
    }
}

impl Drop for Clay {
    fn drop(&mut self) {
        unsafe {
            if Clay_GetCurrentContext() == self.context {
                Clay_SetCurrentContext(core::ptr::null_mut());
            }
        }
        // Release user-owned data before the arena is freed by field drop.
        #[cfg(feature = "std")]
        drop(self.text_measure_callback.take());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use color::Color;
    use layout::{Padding, Sizing};

    fn text_width<'a: 'r, 'r>(layout: &mut ClayLayoutScope<'a, 'r, (), ()>, text: &'r str) -> f32 {
        layout.text(text, TextConfig::new().font_size(12).end());
        layout
            .end()
            .find(|command| {
                matches!(
                    command.config,
                    render_commands::RenderCommandConfig::Text(_)
                )
            })
            .expect("the layout must contain text")
            .bounding_box
            .width
    }

    #[test]
    fn text_measure_callbacks_release_captures_and_userdata() {
        use std::{cell::Cell, rc::Rc};

        struct CountDrop(Rc<Cell<usize>>);
        impl Drop for CountDrop {
            fn drop(&mut self) {
                self.0.set(self.0.get() + 1);
            }
        }

        #[repr(align(64))]
        struct UserData {
            _owned: CountDrop,
            width: f32,
        }

        for finish_with_userdata in [false, true] {
            let drops = Rc::new(Cell::new(0));
            let mut clay = Clay::new(Dimensions::new(800.0, 600.0));
            let mut owned = 0;
            for (i, text) in ["one", "two", "three", "four"].into_iter().enumerate() {
                let previous_owned = owned;
                let capture = CountDrop(drops.clone());
                let width = 7.0 + 3.0 * i as f32;
                if (i % 2 == 1) == finish_with_userdata {
                    let data = UserData {
                        _owned: CountDrop(drops.clone()),
                        width,
                    };
                    clay.set_measure_text_function_user_data(data, move |text, config, data| {
                        let _keep_capture_alive = &capture;
                        Dimensions::new(text.len() as f32 * data.width, config.font_size as f32)
                    });
                    owned += 2;
                } else {
                    clay.set_measure_text_function(move |text, config| {
                        let _keep_capture_alive = &capture;
                        Dimensions::new(text.len() as f32 * width, config.font_size as f32)
                    });
                    owned += 1;
                }
                assert_eq!(
                    drops.get(),
                    previous_owned,
                    "replacement must release the old callback"
                );

                let command_width = text_width(&mut clay.begin(), text);
                assert_eq!(command_width, [21.0, 30.0, 65.0, 64.0][i]);
            }
            drop(clay);
            assert_eq!(
                drops.get(),
                owned,
                "shutdown must release the last callback"
            );
        }
    }

    #[test]
    fn layout_state_is_restored_on_unwind() {
        let mut clay = Clay::new(Dimensions::new(800.0, 600.0));
        clay.set_measure_text_function(|s, _| Dimensions::new(4.0 * s.len() as f32, 12.0));

        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut layout = clay.begin::<(), ()>();
            layout.with(&Declaration::new(), |layout| {
                layout.text("during unwind", TextConfig::new().font_size(12).end());
                panic!("leave layout before explicitly ending it");
            });
        }));
        assert!(result.is_err());
        assert_eq!(text_width(&mut clay.begin(), "after"), 20.0);
    }

    #[test]
    fn dynamic_text_is_owned_until_rendering_finishes() {
        let mut clay = Clay::new(Dimensions::new(800.0, 600.0));
        clay.set_measure_text_function(|s, _| Dimensions::new(s.len() as f32, 12.0));

        {
            let mut layout = clay.begin::<(), ()>();
            {
                let temporary = format!("dynamic {}", 42);
                layout.text(&temporary, TextConfig::new().font_size(12).end());
            }
            let rendered = layout
                .end()
                .find_map(|command| match command.config {
                    render_commands::RenderCommandConfig::Text(text) => Some(text.text.to_owned()),
                    _ => None,
                })
                .expect("the dynamic text must be rendered");
            assert_eq!(rendered, "dynamic 42");
        }

        assert_eq!(clay.layout_text.borrow().len(), 1);
        drop(clay.begin::<(), ()>());
        assert!(clay.layout_text.borrow().is_empty());
    }

    #[test]
    fn raw_callback_replacement_releases_the_safe_callback() {
        use std::{cell::Cell, rc::Rc};

        struct CountDrop(Rc<Cell<usize>>);
        impl Drop for CountDrop {
            fn drop(&mut self) {
                self.0.set(self.0.get() + 1);
            }
        }

        unsafe extern "C" fn raw_measure(
            text: Clay_StringSlice,
            _: *mut Clay_TextElementConfig,
            _: *mut core::ffi::c_void,
        ) -> Clay_Dimensions {
            Clay_Dimensions {
                width: text.length as f32,
                height: 1.0,
            }
        }

        let drops = Rc::new(Cell::new(0));
        let capture = CountDrop(drops.clone());
        let mut clay = Clay::new(Dimensions::new(800.0, 600.0));
        clay.set_measure_text_function(move |text, _| {
            let _keep_capture_alive = &capture;
            Dimensions::new(text.len() as f32, 1.0)
        });

        unsafe {
            clay.set_measure_text_function_unsafe(raw_measure, core::ptr::null_mut());
        }
        assert_eq!(drops.get(), 1);
        assert_eq!(text_width(&mut clay.begin(), "raw"), 3.0);
    }

    #[test]
    fn contexts_are_isolated_between_threads() {
        use std::sync::{Arc, Barrier};

        let barrier = Arc::new(Barrier::new(2));
        let threads = [3.0, 11.0].map(|scale| {
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                let mut clay = Clay::new(Dimensions::new(800.0, 600.0));
                clay.set_measure_text_function(move |text, _| {
                    Dimensions::new(scale * text.len() as f32, 12.0)
                });
                barrier.wait();
                let width = text_width(&mut clay.begin(), "thread");
                width
            })
        });

        let widths = threads.map(|thread| thread.join().expect("layout thread must not panic"));
        assert_eq!(widths, [18.0, 66.0]);
    }

    #[rustfmt::skip]
    #[test]
    fn test_begin() {
        let mut clay = Clay::new(Dimensions::new(800.0, 600.0));

        clay.set_measure_text_function_user_data(0u32, |text, _config, data| {
            println!(
                "set_measure_text_function_user_data {:?} count {:?}",
                text, data
            );
            *data += 1;
            Dimensions::default()
        });

        let mut clay = clay.begin::<(), ()>();

        clay.with(&Declaration::new()
            .id(clay.id("parent_rect"))
            .layout()
                .width(Sizing::Fixed(100.0))
                .height(Sizing::Fixed(100.0))
                .padding(Padding::all(10))
                .end()
            .background_color(Color::rgb(255., 255., 255.)), |clay|
        {
            clay.with(&Declaration::new()
                .layout()
                    .width(Sizing::Fixed(100.0))
                    .height(Sizing::Fixed(100.0))
                    .padding(Padding::all(10))
                    .end()
                .background_color(Color::rgb(255., 255., 255.)), |clay|
            {
                clay.with(&Declaration::new()
                    .id(clay.id("rect_under_rect"))
                    .layout()
                        .width(Sizing::Fixed(100.0))
                        .height(Sizing::Fixed(100.0))
                        .padding(Padding::all(10))
                        .end()
                    .background_color(Color::rgb(255., 255., 255.)), |clay|
                    {
                        clay.text("test", TextConfig::new()
                            .color(Color::rgb(255., 255., 255.))
                            .font_size(24)
                            .end());
                    },
                );
            });
        });

        clay.with(&Declaration::new()
            .id(clay.id_index("border_container", 1))
            .layout()
                .padding(Padding::all(16))
                .end()
            .border()
                .color(Color::rgb(255., 255., 0.))
                .all_directions(2)
                .end()
            .corner_radius().all(10.0).end(), |clay|
        {
            clay.with(&Declaration::new()
                .id(clay.id("rect_under_border"))
                .layout()
                    .width(Sizing::Fixed(50.0))
                    .height(Sizing::Fixed(50.0))
                    .end()
                .background_color(Color::rgb(0., 255., 255.)), |_clay| {},
            );
        });

        let items = clay.end();

        for item in items {
            println!(
                "id: {}\nbbox: {:?}\nconfig: {:?}",
                item.id, item.bounding_box, item.config,
            );
        }
    }

    #[rustfmt::skip]
    #[test]
    fn test_simple_text_measure() {
        let mut clay = Clay::new(Dimensions::new(800.0, 600.0));

        clay.set_measure_text_function(|_text, _config| {
            Dimensions::default()
        });

        let mut clay = clay.begin::<(), ()>();

        clay.with(&Declaration::new()
            .id(clay.id("parent_rect"))
            .layout()
                .width(Sizing::Fixed(100.0))
                .height(Sizing::Fixed(100.0))
                .padding(Padding::all(10))
                .end()
            .background_color(Color::rgb(255., 255., 255.)), |clay|
        {
            clay.text("test", TextConfig::new()
                .color(Color::rgb(255., 255., 255.))
                .font_size(24)
                .end());
        });

        let _items = clay.end();
    }
}
