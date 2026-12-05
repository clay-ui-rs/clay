use crate::bindings::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ErrorType {
    /// Thrown if the text measurement function is never provided to clay and you try using
    /// `Clay::text`
    TextMeasurementFunctionNotProvided =
        Clay_ErrorType_CLAY_ERROR_TYPE_TEXT_MEASUREMENT_FUNCTION_NOT_PROVIDED,
    ArenaCapacityExceeded = Clay_ErrorType_CLAY_ERROR_TYPE_ARENA_CAPACITY_EXCEEDED,
    ElementsCapacityExceeded = Clay_ErrorType_CLAY_ERROR_TYPE_ELEMENTS_CAPACITY_EXCEEDED,
    TextMeasurementCapacityExceeded =
        Clay_ErrorType_CLAY_ERROR_TYPE_TEXT_MEASUREMENT_CAPACITY_EXCEEDED,
    /// Thrown if you are trying to use an id that's already used by some other element
    DuplicateId = Clay_ErrorType_CLAY_ERROR_TYPE_DUPLICATE_ID,
    /// Floating container require a parent, the following error is thrown if the parent is not
    /// found
    FloatingContainerParentNotFound =
        Clay_ErrorType_CLAY_ERROR_TYPE_FLOATING_CONTAINER_PARENT_NOT_FOUND,
    PercentageOverOne = Clay_ErrorType_CLAY_ERROR_TYPE_PERCENTAGE_OVER_1,
    InternalError = Clay_ErrorType_CLAY_ERROR_TYPE_INTERNAL_ERROR,
    UnbalancedOpenClose = Clay_ErrorType_CLAY_ERROR_TYPE_UNBALANCED_OPEN_CLOSE,
}

#[derive(Debug, Clone, Copy)]
pub struct Error<'a> {
    pub type_: ErrorType,
    pub text: &'a str,
}

impl Error<'_> {
    #[allow(non_upper_case_globals)]
    pub(crate) unsafe fn from_clay(value: Clay_ErrorData) -> Self {
        let type_ = match value.errorType {
            Clay_ErrorType_CLAY_ERROR_TYPE_TEXT_MEASUREMENT_FUNCTION_NOT_PROVIDED => {
                ErrorType::TextMeasurementFunctionNotProvided
            }
            Clay_ErrorType_CLAY_ERROR_TYPE_ARENA_CAPACITY_EXCEEDED => {
                ErrorType::ArenaCapacityExceeded
            }
            Clay_ErrorType_CLAY_ERROR_TYPE_ELEMENTS_CAPACITY_EXCEEDED => {
                ErrorType::ElementsCapacityExceeded
            }
            Clay_ErrorType_CLAY_ERROR_TYPE_TEXT_MEASUREMENT_CAPACITY_EXCEEDED => {
                ErrorType::TextMeasurementCapacityExceeded
            }
            Clay_ErrorType_CLAY_ERROR_TYPE_DUPLICATE_ID => ErrorType::DuplicateId,
            Clay_ErrorType_CLAY_ERROR_TYPE_FLOATING_CONTAINER_PARENT_NOT_FOUND => {
                ErrorType::FloatingContainerParentNotFound
            }
            Clay_ErrorType_CLAY_ERROR_TYPE_PERCENTAGE_OVER_1 => ErrorType::PercentageOverOne,
            Clay_ErrorType_CLAY_ERROR_TYPE_UNBALANCED_OPEN_CLOSE => ErrorType::UnbalancedOpenClose,
            _ => ErrorType::InternalError,
        };
        let text = unsafe {
            core::str::from_utf8_unchecked(core::slice::from_raw_parts(
                value.errorText.chars.cast::<u8>(),
                value.errorText.length as usize,
            ))
        };
        Self { type_, text }
    }
}
