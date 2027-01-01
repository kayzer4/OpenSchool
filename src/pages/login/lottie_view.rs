use day::prelude::*;
use day_piece_lottie::lottie;

pub fn duck_intro_animation(size: f64) -> impl Piece {
    lottie("animations/duck_intro").frame(size, size)
}

pub fn duck_login_animation(size: day::tween::Tweened<f64>) -> impl Piece {
    let width = size.clone();
    lottie("animations/duck_login").frame(move || width.get(), move || size.get())
}

pub fn duck_password_animation(size: f64) -> impl Piece {
    lottie("animations/duck_password").frame(size, size)
}
