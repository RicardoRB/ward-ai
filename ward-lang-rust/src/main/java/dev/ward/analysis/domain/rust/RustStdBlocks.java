package dev.ward.analysis.domain.rust;

/**
 * The std methods whose return type {@link RustStdTable} knows, written from the std documentation.
 * One block per receiver type: the header names the receiver and its type arguments, then each
 * method with its return type in the notation of {@link RustTypeSpecs}. A method that is left out
 * is unknown; a method whose result depends on a closure or on inference is always left out.
 */
final class RustStdBlocks {
  /** Methods of std types, by receiver. */
  static final String METHODS = """
      String
        len usize capacity usize is_empty bool as_str &str as_mut_str &mutstr as_bytes &[u8]
        push () push_str () clear () truncate () insert () insert_str () reserve ()
        into_bytes Vec<u8> pop Option<char> remove char retain () drain Iterator<char>
        extend () shrink_to_fit () into_boxed_str Box<str> split_off String
      str
        len usize is_empty bool to_lowercase String to_uppercase String to_ascii_lowercase String
        to_ascii_uppercase String as_bytes &[u8] chars Iterator<char> bytes Iterator<u8>
        char_indices Iterator<(usize,char)> lines Iterator<&str> split_whitespace Iterator<&str>
        split Iterator<&str> rsplit Iterator<&str> split_terminator Iterator<&str>
        splitn Iterator<&str> rsplitn Iterator<&str> split_ascii_whitespace Iterator<&str>
        trim &str trim_start &str trim_end &str trim_matches &str trim_start_matches &str
        trim_end_matches &str contains bool starts_with bool ends_with bool
        find Option<usize> rfind Option<usize> repeat String replace String replacen String
        eq_ignore_ascii_case bool strip_prefix Option<&str> strip_suffix Option<&str>
        split_once Option<(&str,&str)> rsplit_once Option<(&str,&str)> is_char_boundary bool
        matches Iterator<&str> match_indices Iterator<(usize,&str)> into_string String
        is_ascii bool make_ascii_lowercase () make_ascii_uppercase ()
      [T]
        len usize is_empty bool first Option<&T> last Option<&T> first_mut Option<&mutT>
        last_mut Option<&mutT> iter Iterator<&T> iter_mut Iterator<&mutT> to_vec Vec<T>
        windows Iterator<&[T]> chunks Iterator<&[T]> chunks_exact Iterator<&[T]>
        rchunks Iterator<&[T]> contains bool starts_with bool ends_with bool
        binary_search Result<usize,usize> sort () sort_unstable () reverse () swap ()
        fill () copy_from_slice () clone_from_slice () split_at (&[T],&[T])
        split_first Option<(&T,&[T])> split_last Option<(&T,&[T])> is_sorted bool
        into_vec Vec<T> repeat Vec<T> rotate_left ()
        rotate_right () swap_with_slice () split_at_mut (&mut[T],&mut[T])
       
      Vec<T>
        capacity usize push () pop Option<T> clear () truncate () insert () remove T
        swap_remove T extend () append () resize () retain () dedup () drain Iterator<T>
        split_off Vec<T> as_slice &[T] as_mut_slice &mut[T] reserve () shrink_to_fit ()
        into_boxed_slice Box<[T]> extend_from_slice () dedup_by_key () leak &mut[T]
        splice Iterator<T> extract_if Iterator<T> pop_if Option<T>
      VecDeque<T>
        len usize is_empty bool capacity usize push_back () push_front () pop_back Option<T>
        pop_front Option<T> front Option<&T> back Option<&T> front_mut Option<&mutT>
        back_mut Option<&mutT> iter Iterator<&T> iter_mut Iterator<&mutT> clear ()
        contains bool get Option<&T> get_mut Option<&mutT> drain Iterator<T> truncate ()
        make_contiguous &mut[T] remove Option<T> insert () extend () append () retain ()
        swap () rotate_left () rotate_right () resize ()
      HashMap<K,V>
        len usize is_empty bool capacity usize get Option<&V> get_mut Option<&mutV>
        insert Option<V> remove Option<V> contains_key bool keys Iterator<&K> values Iterator<&V>
        values_mut Iterator<&mutV> iter Iterator<(&K,&V)> iter_mut Iterator<(&K,&mutV)>
        drain Iterator<(K,V)> clear () retain () extend () entry Entry<K,V> into_keys Iterator<K>
        into_values Iterator<V> get_key_value Option<(&K,&V)> remove_entry Option<(K,V)>
        reserve () shrink_to_fit ()
      BTreeMap<K,V>
        len usize is_empty bool get Option<&V> get_mut Option<&mutV> insert Option<V>
        remove Option<V> contains_key bool keys Iterator<&K> values Iterator<&V>
        values_mut Iterator<&mutV> iter Iterator<(&K,&V)> iter_mut Iterator<(&K,&mutV)>
        clear () retain () extend () entry Entry<K,V> into_keys Iterator<K>
        into_values Iterator<V> first_key_value Option<(&K,&V)> last_key_value Option<(&K,&V)>
        pop_first Option<(K,V)> pop_last Option<(K,V)> range Iterator<(&K,&V)>
        get_key_value Option<(&K,&V)> remove_entry Option<(K,V)> append () split_off BTreeMap<K,V>
      Entry<K,V>
        or_insert &mutV or_insert_with &mutV or_default &mutV or_insert_with_key &mutV
        key &K
      HashSet<T>
        len usize is_empty bool capacity usize contains bool insert bool remove bool
        iter Iterator<&T> drain Iterator<T> clear () retain () extend () take Option<T>
        get Option<&T> replace Option<T> union Iterator<&T> intersection Iterator<&T>
        difference Iterator<&T> symmetric_difference Iterator<&T> is_subset bool
        is_superset bool is_disjoint bool reserve () shrink_to_fit ()
      BTreeSet<T>
        len usize is_empty bool contains bool insert bool remove bool iter Iterator<&T>
        clear () retain () extend () take Option<T> get Option<&T> replace Option<T>
        first Option<&T> last Option<&T> pop_first Option<T> pop_last Option<T>
        range Iterator<&T> union Iterator<&T> intersection Iterator<&T> difference Iterator<&T>
        is_subset bool is_superset bool is_disjoint bool append () split_off BTreeSet<T>
      BinaryHeap<T>
        len usize is_empty bool push () pop Option<T> peek Option<&T> clear () iter Iterator<&T>
        into_sorted_vec Vec<T> into_vec Vec<T> drain Iterator<T> append ()
      Option<T>
        is_some bool is_none bool is_some_and bool is_none_or bool unwrap T expect T
        unwrap_or T unwrap_or_default T unwrap_or_else T unwrap_unchecked T
        as_ref Option<&T> as_mut Option<&mutT> take Option<T> take_if Option<T>
        replace Option<T> insert &mutT get_or_insert &mutT get_or_insert_with &mutT
        filter Option<T> or Option<T> or_else Option<T> xor Option<T> iter Iterator<&T>
        iter_mut Iterator<&mutT> ok_or Result<T,_> ok_or_else Result<T,_>
        cloned Option<~T> copied Option<~T>
      Result<T,E>
        is_ok bool is_err bool is_ok_and bool is_err_and bool ok Option<T> err Option<E>
        unwrap T expect T unwrap_err E expect_err E unwrap_or T unwrap_or_default T
        unwrap_or_else T unwrap_unchecked T as_ref Result<&T,&E> as_mut Result<&mutT,&mutE>
        iter Iterator<&T> or Result<T,_> cloned Result<~T,E> copied Result<~T,E>
        into_ok T
      Box<T>
        into_inner T leak &mutT
      Rc<T>
        clone Self
      Arc<T>
        clone Self
      RefCell<T>
        borrow Ref<T> borrow_mut RefMut<T> try_borrow Result<Ref<T>,_>
        try_borrow_mut Result<RefMut<T>,_> into_inner T get_mut &mutT replace T take T
      Cell<T>
        get T set () replace T take T into_inner T
      Mutex<T>
        lock Result<MutexGuard<T>,_> try_lock Result<MutexGuard<T>,_> get_mut Result<&mutT,_>
        into_inner Result<T,_> is_poisoned bool
      RwLock<T>
        read Result<RwLockReadGuard<T>,_> write Result<RwLockWriteGuard<T>,_>
        try_read Result<RwLockReadGuard<T>,_> try_write Result<RwLockWriteGuard<T>,_>
        get_mut Result<&mutT,_> into_inner Result<T,_> is_poisoned bool
      Iterator<T>
        next Option<T> next_back Option<T> nth Option<T> nth_back Option<T> last Option<T>
        count usize min Option<T> max Option<T> rev Iterator<T> skip Iterator<T>
        take Iterator<T> step_by Iterator<T> skip_while Iterator<T> take_while Iterator<T>
        peekable Iterator<T> fuse Iterator<T> cycle Iterator<T> chain Iterator<T>
        filter Iterator<T> inspect Iterator<T> enumerate Iterator<(usize,T)>
        cloned Iterator<~T> copied Iterator<~T> any bool all bool find Option<T>
        position Option<usize> rposition Option<usize> for_each () by_ref &mutIterator<T>
        into_iter Iterator<T> peek Option<&T> len usize size_hint (usize,Option<usize>)
        zip Iterator<(T,_)>
      PathBuf
        push () pop bool set_extension bool set_file_name () clear ()
        into_os_string OsString as_path &Path into_boxed_path Box<Path>
      Path
        exists bool is_file bool is_dir bool is_absolute bool is_relative bool has_root bool
        join PathBuf with_extension PathBuf with_file_name PathBuf to_path_buf PathBuf
        to_str Option<&str> to_string_lossy Cow<str> extension Option<&OsStr>
        file_name Option<&OsStr> file_stem Option<&OsStr> parent Option<&Path>
        display Display starts_with bool ends_with bool strip_prefix Result<&Path,_>
        ancestors Iterator<&Path> components Iterator<_> iter Iterator<&OsStr>
        canonicalize Result<PathBuf,_> read_dir Result<ReadDir,_> metadata Result<Metadata,_>
        as_os_str &OsStr try_exists Result<bool,_>
      Instant
        elapsed Duration duration_since Duration saturating_duration_since Duration
        checked_duration_since Option<Duration> checked_add Option<Instant>
        checked_sub Option<Instant>
      Duration
        as_secs u64 as_millis u128 as_micros u128 as_nanos u128 as_secs_f64 f64 as_secs_f32 f32
        subsec_nanos u32 subsec_millis u32 subsec_micros u32 is_zero bool
        checked_add Option<Duration> checked_sub Option<Duration>
        saturating_sub Duration saturating_add Duration mul_f64 Duration
      OpenOptions
        read &mutOpenOptions write &mutOpenOptions append &mutOpenOptions
        truncate &mutOpenOptions create &mutOpenOptions create_new &mutOpenOptions
        open Result<File,_>
      Command
        arg &mutCommand args &mutCommand env &mutCommand envs &mutCommand
        env_remove &mutCommand env_clear &mutCommand current_dir &mutCommand
        stdin &mutCommand stdout &mutCommand stderr &mutCommand spawn Result<Child,_>
        status Result<ExitStatus,_> output Result<Output,_>
      Child
        wait Result<ExitStatus,_> kill Result<(),_> id u32 try_wait Result<Option<ExitStatus>,_>
        wait_with_output Result<Output,_>
      int
        abs Self pow Self min Self max Self clamp Self saturating_add Self saturating_sub Self
        saturating_mul Self wrapping_add Self wrapping_sub Self wrapping_mul Self wrapping_neg Self
        checked_add Option<Self> checked_sub Option<Self> checked_mul Option<Self>
        checked_div Option<Self> checked_rem Option<Self> checked_pow Option<Self>
        checked_neg Option<Self> count_ones u32 count_zeros u32 leading_zeros u32
        trailing_zeros u32 is_power_of_two bool next_power_of_two Self rem_euclid Self
        div_euclid Self signum Self is_positive bool is_negative bool isqrt Self ilog2 u32
        ilog10 u32 swap_bytes Self reverse_bits Self rotate_left Self rotate_right Self
        midpoint Self div_ceil Self next_multiple_of Self is_multiple_of bool
      float
        abs Self sqrt Self cbrt Self powi Self powf Self floor Self ceil Self round Self
        trunc Self fract Self sin Self cos Self tan Self asin Self acos Self atan Self
        atan2 Self sinh Self cosh Self tanh Self exp Self exp2 Self exp_m1 Self ln Self
        ln_1p Self log Self log10 Self log2 Self hypot Self signum Self recip Self
        to_degrees Self to_radians Self min Self max Self clamp Self mul_add Self copysign Self
        rem_euclid Self div_euclid Self is_nan bool is_infinite bool is_finite bool
        is_normal bool is_sign_negative bool is_sign_positive bool total_cmp Ordering
      Ordering
        reverse Ordering then Ordering is_lt bool is_le bool is_gt bool is_ge bool is_eq bool
        is_ne bool
      bool
        then_some Option<$0> not bool
      char
        is_alphabetic bool is_numeric bool is_alphanumeric bool is_whitespace bool
        is_uppercase bool is_lowercase bool is_control bool is_digit bool is_ascii bool
        is_ascii_digit bool is_ascii_alphabetic bool is_ascii_alphanumeric bool
        is_ascii_uppercase bool is_ascii_lowercase bool is_ascii_punctuation bool
        is_ascii_whitespace bool is_ascii_hexdigit bool to_digit Option<u32> len_utf8 usize
        to_ascii_lowercase char to_ascii_uppercase char eq_ignore_ascii_case bool
        to_lowercase Iterator<char> to_uppercase Iterator<char>
      """;

  /** Associated functions and free functions of std, by {@code Type::name}. */
  static final String FUNCTIONS = """
      String::new String String::from String String::with_capacity String
      String::from_utf8 Result<String,_> String::from_utf8_lossy Cow<str>
      String::from_utf16 Result<String,_>
      str::from_utf8 Result<&str,_> Vec::new Vec<_> Vec::with_capacity Vec<_>
      Vec::from Vec<_> VecDeque::new VecDeque<_> VecDeque::with_capacity VecDeque<_>
      HashMap::new HashMap<_,_> HashMap::with_capacity HashMap<_,_>
      HashSet::new HashSet<_> HashSet::with_capacity HashSet<_>
      BTreeMap::new BTreeMap<_,_> BTreeSet::new BTreeSet<_> BinaryHeap::new BinaryHeap<_>
      Box::new Box<$0> Rc::new Rc<$0> Arc::new Arc<$0> Rc::clone ~$0 Arc::clone ~$0
      RefCell::new RefCell<$0> Cell::new Cell<$0> Mutex::new Mutex<$0> RwLock::new RwLock<$0>
      Some Option<$0> Ok Result<$0,_> Err Result<_,$0>
      PathBuf::new PathBuf PathBuf::from PathBuf Path::new &Path
      Instant::now Instant Duration::from_secs Duration Duration::from_millis Duration
      Duration::from_micros Duration Duration::from_nanos Duration Duration::from_secs_f64 Duration
      Duration::from_secs_f32 Duration Duration::new Duration SystemTime::now SystemTime
      OpenOptions::new OpenOptions Command::new Command File::open Result<File,_>
      File::create Result<File,_> File::create_new Result<File,_>
      fs::read_to_string Result<String,_> fs::read Result<Vec<u8>,_> fs::write Result<(),_>
      fs::create_dir Result<(),_> fs::create_dir_all Result<(),_> fs::remove_file Result<(),_>
      fs::remove_dir Result<(),_> fs::remove_dir_all Result<(),_> fs::metadata Result<Metadata,_>
      fs::read_dir Result<ReadDir,_> fs::copy Result<u64,_> fs::rename Result<(),_>
      env::var Result<String,_> env::args Iterator<String> env::vars Iterator<(String,String)>
      env::current_dir Result<PathBuf,_> io::stdin Stdin io::stdout Stdout io::stderr Stderr
      mem::replace ~$0 mem::take ~$0 mem::size_of usize process::id u32
      i8::from_str_radix Result<i8,_> i16::from_str_radix Result<i16,_>
      i32::from_str_radix Result<i32,_> i64::from_str_radix Result<i64,_>
      isize::from_str_radix Result<isize,_> u8::from_str_radix Result<u8,_>
      u16::from_str_radix Result<u16,_> u32::from_str_radix Result<u32,_>
      u64::from_str_radix Result<u64,_> usize::from_str_radix Result<usize,_>
      char::from_u32 Option<char> char::from_digit Option<char> char::from char
      """;

  private RustStdBlocks() {}
}
