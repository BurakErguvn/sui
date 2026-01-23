module main_pkg::main {
    use dep_pkg::dep;

    public fun call_dep(): u64 {
        dep::hello()
    }
}
