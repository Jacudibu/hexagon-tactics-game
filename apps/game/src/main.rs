fn main() {
    client::create_client_app()
        .add_plugins(server::ServerPlugin)
        .run();
}
