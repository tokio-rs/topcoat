/// The value of an expression written with `expr!`.
pub struct Expr<T> {
    value: T,
}

impl<T> Expr<T> {
    #[doc(hidden)]
    #[inline]
    pub fn new(value: T) -> Self {
        Self { value }
    }

    /// Returns the value the expression evaluated to.
    #[inline]
    pub fn into_value(self) -> T {
        self.value
    }
}
