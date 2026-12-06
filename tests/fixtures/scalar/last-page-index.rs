pub fn last_page_index(items: i64, size: i64) -> i64 {
    if items <= 0 || size <= 0 {
        return -1;
    }
    let last = items - 1;
    return last / size;
}
