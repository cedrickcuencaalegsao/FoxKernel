pub fn print_fox() {
    use crate::vga::{set_color, Color};

    set_color(Color::LightRed, Color::Black);
    crate::println!(r"                                   ");
    crate::println!(r"    z z z");
    crate::println!(r"     z z      |\          _    \-;;,");
    crate::println!(r"             /,`.-'`'--._/ )  `\--;,.");
    crate::println!(r"            |,4-  ) )_   .;.(   `'-'");
    crate::println!(r"           '---''(_/._)-'(_\_)");
    crate::println!(r"                                  ");
    crate::println!(r"  ==================================");
    crate::println!(r"  =         Fox OS v0.1.0          =");
    crate::println!(r"  =         June 4, 2026           =");
    crate::println!(r"  ==================================");

    set_color(Color::White, Color::Black);
}
