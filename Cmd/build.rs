#[path = "../shared/win_resource.rs"]
mod win_resource;
fn main() -> std::io::Result<()> {
    win_resource::resource(false)
}
