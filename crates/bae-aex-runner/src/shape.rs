//! What a function pointer takes and gives, as numbers a test can compare: how large each
//! argument is and whether it goes where numbers with a point go. A suite's function that is
//! put into the table of a version where it takes something else is found this way.

use std::any::TypeId;
use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

/// The arguments, then what is given back: bytes, and whether it is a number with a point.
pub(crate) type Shape = Vec<(usize, bool)>;

pub(crate) trait Shaped {
    fn shape() -> Shape;
}

fn of<T: 'static>() -> (usize, bool) {
    let float = [TypeId::of::<f64>(), TypeId::of::<f32>()].contains(&TypeId::of::<T>());
    (size_of::<T>(), float)
}

macro_rules! shaped {
    ($($arg:ident)*) => {
        impl<$($arg: 'static,)* R: 'static> Shaped for unsafe extern "C" fn($($arg),*) -> R {
            fn shape() -> Shape {
                vec![$(of::<$arg>(),)* of::<R>()]
            }
        }
    };
}
shaped!();
shaped!(A);
shaped!(A B);
shaped!(A B C);
shaped!(A B C D);
shaped!(A B C D E);
shaped!(A B C D E F);
shaped!(A B C D E F G);
shaped!(A B C D E F G H);
shaped!(A B C D E F G H I);
shaped!(A B C D E F G H I J);
shaped!(A B C D E F G H I J K);
shaped!(A B C D E F G H I J K L);
shaped!(A B C D E F G H I J K L M);
shaped!(A B C D E F G H I J K L M N);
shaped!(A B C D E F G H I J K L M N O);
shaped!(A B C D E F G H I J K L M N O P);
shaped!(A B C D E F G H I J K L M N O P Q);
shaped!(A B C D E F G H I J K L M N O P Q S);

/// The shape of a field of the bindings' struct `S`.
pub(crate) fn field<S, F: Shaped>(_: fn(&S) -> Option<F>) -> Shape {
    F::shape()
}

/// The functions put into tables ([`slot!`]), by where they are.
static PUT: Mutex<Option<HashMap<usize, Shape>>> = Mutex::new(None);

pub(crate) fn put<F: Shaped>(function: usize) {
    let mut all = PUT.lock().unwrap_or_else(PoisonError::into_inner);
    all.get_or_insert_default().insert(function, F::shape());
}

/// The shape of the function at `function`, if [`slot!`] put it into a table.
pub(crate) fn at(function: usize) -> Option<Shape> {
    let all = PUT.lock().unwrap_or_else(PoisonError::into_inner);
    all.as_ref()?.get(&function).cloned()
}
