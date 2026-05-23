use crossterm::{
    cursor, 
    event::{self, KeyCode, KeyEvent}, 
    execute, 
    terminal::{self, Clear, ClearType}, };
use snap::raw::{Decoder, Encoder};
use std::{
    fs, 
    io::{self, Write}, 
    path::{Path, PathBuf}, 
    sync::Arc};
use sha2::{Digest, Sha256};
use rayon::prelude::*;
use num_cpus;
use hex;

//const SIZE_OF_CHUNK: usize = 1024 * 1024;
//const SIZE_OF_CHUNK: usize = 1024;
const SIZE_OF_CHUNK: usize = 2^16;
const NUM_OF_ROWS: usize = 16;
const NUM_OF_COLS: usize = 64;
const SIZE_OF_PAGES: usize = NUM_OF_ROWS * NUM_OF_COLS;

struct ActiveStates {
    index_of_chunk: usize, 
    index_of_page: usize, 
    data: String, 
}

fn pmod(mut a: u128, mut b: u128, m: u128) -> u128 {
    let mut res = 1;
    a %= m;
    while b > 0 {
        if b % 2 == 1 { res = (res * a) % m; }
        a = (a * a) % m;
        b /= 2;
    }
    res
}

fn sterm(n: usize, j: usize) -> f64 {
    let mut s = 0.0;
    for k in 0..=n {
        let r = (8 * k + j) as u128;
        s = (s + (pmod(16, (n-k) as u128, r) as f64 / r as f64 )) % 1.0;
    }
    for k in (n + 1)..(n + 50) {
        let term = 16.0f64.powi(n as i32 - k as i32) / (8 * k + j) as f64;
        if term < 1e-15 { break; }
        s = (s + term) % 1.0;
    }
    s
}

fn fetch_hex_dig(n: usize) -> char {
    let val = 4.0 * sterm(n, 1) - 2.0 * sterm(n, 4) - sterm(n, 5) - sterm(n, 6);
    let mut fract = val % 1.0;
    if fract < 0.0 { fract += 1.0; }
    std::char::from_digit((fract * 16.0) as u32, 16).unwrap_or('0')
}

fn fetch_path_of_chunk(index_of_chunk: usize, data: &str) -> PathBuf {
    let mut hasher = Sha256::new();
    hasher.update(data[..16.min(data.len())].as_bytes());
    let hash_name = hex::encode(&hasher.finalize()[..8]);
    PathBuf::from(format!("dataset/chunk_{}_{}.snap", index_of_chunk, hash_name))
}

fn is_there_a_chunk(index_of_chunk: usize) -> Option<PathBuf> {
    let dir = PathBuf::from("dataset");
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with(&format!("chunk_{}_", index_of_chunk)) {
                return Some(entry.path());
            }
        }
    }
    None
}

fn push_chunk(index_of_chunk: usize, data: &str) -> io::Result<()> {
    fs::create_dir_all("dataset")?;
    let path = fetch_path_of_chunk(index_of_chunk, data);
    let compressor = Encoder::new().compress_vec(data.as_bytes())
        .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
    fs::write(path, compressor)
}

fn grab_chunk(path: PathBuf) -> io::Result<String> {
    let compressor = fs::read(path)?;
    let decompressor = Decoder::new().decompress_vec(&compressor)
        .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
    Ok(String::from_utf8_lossy(&decompressor).into_owned())
}

fn check_chunk(index_of_chunk: usize) -> String {
    if let Some(path) = is_there_a_chunk(index_of_chunk) {
        let data = grab_chunk(path).expect("770-002");
        if data.len() == SIZE_OF_CHUNK { return data; }
    }

    let start_offs = (index_of_chunk - 1) * SIZE_OF_CHUNK;
    println!("\n Chunk {} Digit {}", index_of_chunk, start_offs);

    let data: String = (0..SIZE_OF_CHUNK)
        .into_par_iter()
        .map(|i| fetch_hex_dig(start_offs + i))
        .collect();

    push_chunk(index_of_chunk, &data).expect("999-100");
    data
}

fn view_range(state: &ActiveStates) -> io::Result<()> {
    println!("view step");
    let mut sout = io::stdout();
    execute!(sout, Clear(ClearType::All), cursor::MoveTo(0, 0))?;

    let page_val = state.index_of_page - 1;
    let chunk_val = page_val * SIZE_OF_PAGES;

    writeln!(sout, " Chunk {}  Page {}", state.index_of_chunk, state.index_of_page)?;
    //writeln!(sout, "");

    if chunk_val + SIZE_OF_PAGES <= state.data.len() {
        let page_info = &state.data[chunk_val..chunk_val + SIZE_OF_PAGES];
        for r in 0..NUM_OF_ROWS {
            let row = &page_info[r * NUM_OF_COLS..(r+1) * NUM_OF_COLS];
            writeln!(sout, "{}", row)?;
        }
    }
    else {
        writeln!(sout, "720-630")?;
    }

    sout.flush()
}

fn main() -> io::Result<()>{

    println!("main step\n");
    println!("enter digit> ");

    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    let target_dig: usize = input.trim().parse().unwrap_or(0);

    let start_chunk = (target_dig / SIZE_OF_CHUNK) + 1;
    let start_page = ((target_dig % SIZE_OF_CHUNK) / SIZE_OF_PAGES) + 1;

    let mut state = ActiveStates {
        index_of_chunk: start_chunk, 
        index_of_page: start_page, 
        data: check_chunk(start_chunk),
    }; 

    terminal::enable_raw_mode()?;
    execute!(io::stdout(), terminal::EnterAlternateScreen, cursor::Hide)?;

    loop {
        println!("loop step");
        view_range(&state)?;

        if let event::Event::Key(KeyEvent { code, .. }) = event::read()? {
            match code {
                KeyCode::Char('^') => break, 
                KeyCode::Right => {
                    if state.index_of_page < (NUM_OF_COLS * NUM_OF_ROWS) {
                        state.index_of_page += 1;
                    }
                    else {
                        terminal::disable_raw_mode()?;
                        state.index_of_chunk += 1;
                        state.index_of_page = 1;
                        state.data = check_chunk(state.index_of_chunk);
                        terminal::enable_raw_mode()?;
                    }
                }
                KeyCode::Left => {
                    if state.index_of_page > 0 {
                        state.index_of_page -= 1;
                    }
                    else if state.index_of_chunk > 1 {
                        terminal::disable_raw_mode()?;
                        state.index_of_chunk -= 1;
                        state.index_of_page = NUM_OF_COLS * NUM_OF_ROWS;
                        //state.index_of_page = (NUM_OF_COLS * NUM_OF_ROWS) - 1;
                        state.data = check_chunk(state.index_of_chunk);
                        terminal::enable_raw_mode()?;
                    }
                }
                _ => {}
            }
        }
    }

    execute!(io::stdout(), terminal::LeaveAlternateScreen, cursor::Show)?;
    terminal::disable_raw_mode()
}