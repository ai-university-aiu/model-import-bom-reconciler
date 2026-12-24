// Import the error helper - Purpose: A bad mapping file is a schema error
use crate::error_model::{error_model_schema, Outcome};
// Import the name rule - Purpose: Compare distribution names the standard way
use crate::pin_sources::pin_sources_normalize;
// Import the strict parser - Purpose: Refuse repeated keys
use crate::strict_json_checking::strict_json_checking_parse;
// Import ordered collections - Purpose: Stable behavior
use std::collections::{BTreeMap, BTreeSet};

// Bundle the standard library module names - Purpose: These ship with Python and need no pin; the list comes from Python 3.14 plus removed and Python 2 names
const STANDARD_LIBRARY: &str = "BaseHTTPServer CGIHTTPServer ConfigParser Cookie DocXMLRPCServer HTMLParser Queue SimpleHTTPServer SimpleXMLRPCServer SocketServer StringIO Tkinter UserDict UserList UserString __builtin__ __future__ _abc _aix_support _android_support _apple_support _ast _ast_unparse _asyncio _bisect _blake2 _bz2 _codecs _codecs_cn _codecs_hk _codecs_iso2022 _codecs_jp _codecs_kr _codecs_tw _collections _collections_abc _colorize _compat_pickle _contextvars _csv _ctypes _curses _curses_panel _datetime _dbm _decimal _elementtree _frozen_importlib _frozen_importlib_external _functools _gdbm _hashlib _heapq _hmac _imp _interpchannels _interpqueues _interpreters _io _ios_support _json _locale _lsprof _lzma _markupbase _md5 _multibytecodec _multiprocessing _opcode _opcode_metadata _operator _osx_support _overlapped _pickle _posixshmem _posixsubprocess _py_abc _py_warnings _pydatetime _pydecimal _pyio _pylong _pyrepl _queue _random _remote_debugging _scproxy _sha1 _sha2 _sha3 _signal _sitebuiltins _socket _sqlite3 _sre _ssl _stat _statistics _string _strptime _struct _suggestions _symtable _sysconfig _thread _threading_local _tkinter _tokenize _tracemalloc _types _typing _uuid _warnings _weakref _weakrefset _winapi _winreg _wmi _zoneinfo _zstd abc aifc annotationlib antigravity anydbm argparse array ast asynchat asyncio asyncore atexit audioop base64 bdb binascii binhex bisect builtins bz2 cPickle cProfile cStringIO calendar cgi cgitb chunk cmath cmd code codecs codeop collections colorsys commands compileall compression concurrent configparser contextlib contextvars cookielib copy copy_reg copyreg crypt csv ctypes curses dataclasses datetime dbhash dbm decimal difflib dis distutils doctest dumbdbm dummy_thread email encodings ensurepip enum errno exceptions faulthandler fcntl filecmp fileinput fnmatch formatter fractions ftplib functools gc gdbm genericpath getopt getpass gettext glob graphlib grp gzip hashlib heapq hmac html htmlentitydefs http httplib idlelib imaplib imghdr imp importlib inspect io ipaddress itertools json keyword lib2to3 linecache locale logging lzma macpath mailbox mailcap markupbase marshal math mimetypes mmap modulefinder msilib msvcrt multiprocessing netrc nis nntplib nt ntpath nturl2path numbers opcode operator optparse os ossaudiodev parser pathlib pdb pickle pickletools pipes pkgutil platform plistlib poplib posix posixpath pprint profile pstats pty pwd py_compile pyclbr pydoc pydoc_data pyexpat queue quopri random re readline repr reprlib resource rlcompleter robotparser runpy sched secrets select selectors shelve shlex shutil signal site smtpd smtplib sndhdr socket socketserver spwd sqlite3 sre_compile sre_constants sre_parse ssl stat statistics string stringprep struct subprocess sunau symbol symtable sys sysconfig syslog tabnanny tarfile telnetlib tempfile termios textwrap this thread threading time timeit tkinter token tokenize tomllib trace traceback tracemalloc tty turtle turtledemo types typing unicodedata unittest urllib urllib2 urlparse uu uuid venv warnings wave weakref webbrowser whichdb winreg winsound wsgiref xdrlib xml xmlrpc xmlrpclib zipapp zipfile zipimport zlib zoneinfo";

// Bundle the fixed table as module and distributions - Purpose: Visible rules join a module to what installs it
const DISTRIBUTIONS: &str = "Bio=biopython PIL=pillow _catboost=catboost _loss=scikit-learn accelerate=accelerate annoy=annoy arch=arch bs4=beautifulsoup4 catboost=catboost category_encoders=category-encoders cloudpickle=cloudpickle cupy=cupy,cupy-cuda11x,cupy-cuda12x cv2=opencv-python,opencv-python-headless,opencv-contrib-python,opencv-contrib-python-headless cython=cython dask=dask datasets=datasets dateutil=python-dateutil diffusers=diffusers dill=dill einops=einops faiss=faiss-cpu,faiss-gpu fastai=fastai feature_engine=feature-engine flax=flax fsspec=fsspec gensim=gensim google.protobuf=protobuf h5py=h5py hdbscan=hdbscan huggingface_hub=huggingface-hub imblearn=imbalanced-learn implicit=implicit interpret=interpret,interpret-core jax=jax jaxlib=jaxlib joblib=joblib keras=keras lifelines=lifelines lightfm=lightfm lightgbm=lightgbm lightning=lightning matplotlib=matplotlib mlflow=mlflow mlxtend=mlxtend networkx=networkx neuralprophet=neuralprophet ngboost=ngboost nltk=nltk numba=numba numpy=numpy omegaconf=omegaconf onnx=onnx onnxruntime=onnxruntime,onnxruntime-gpu optuna=optuna packaging=packaging pandas=pandas patsy=patsy peft=peft pmdarima=pmdarima polars=polars prophet=prophet pyarrow=pyarrow pydantic=pydantic pyod=pyod pyspark=pyspark pytorch_lightning=pytorch-lightning pytz=pytz ray=ray requests=requests river=river safetensors=safetensors scikeras=scikeras scipy=scipy seaborn=seaborn sentence_transformers=sentence-transformers sentencepiece=sentencepiece shap=shap six=six skimage=scikit-image sklearn=scikit-learn sklearn_pandas=sklearn-pandas skopt=scikit-optimize skorch=skorch sksurv=scikit-survival sktime=sktime spacy=spacy statsmodels=statsmodels sympy=sympy tables=tables tensorflow=tensorflow,tensorflow-cpu,tensorflow-macos,tensorflow-intel tensorflow_hub=tensorflow-hub threadpoolctl=threadpoolctl timm=timm tokenizers=tokenizers torch=torch torchaudio=torchaudio torchvision=torchvision tqdm=tqdm transformers=transformers treelite=treelite tslearn=tslearn umap=umap-learn xarray=xarray xgboost=xgboost,xgboost-cpu yaml=pyyaml yellowbrick=yellowbrick";

// Define the record called MappingTable - Purpose: The bundled rules plus any the user adds
pub struct MappingTable {
// Module prefix to candidate distributions - Purpose: The join table
    distributions: BTreeMap<String, Vec<String>>,
// Modules of the standard library - Purpose: Excluded from the check
    standard: BTreeSet<&'static str>,
// Modules the user calls their own - Purpose: Project code has no pin
    first_party: BTreeSet<String>,
}

// Implement the table - Purpose: Loading and lookup
impl MappingTable {
// Define a function called mapping_table_default - Purpose: The bundled rules
    pub fn mapping_table_default() -> Self {
// Split the bundled text into entries - Purpose: Each entry is module equals distributions
        let distributions = DISTRIBUTIONS.split(' ').filter_map(|entry| entry.split_once('=')).map(|(module, names)| (module.to_string(), names.split(',').map(str::to_string).collect())).collect();
// Return the table - Purpose: No first party modules yet
        MappingTable { distributions, standard: STANDARD_LIBRARY.split(' ').collect(), first_party: BTreeSet::new() }
    }

// Define a function called mapping_table_extend with a user file - Purpose: Add mappings and first party modules
    pub fn mapping_table_extend(&mut self, bytes: &[u8]) -> Outcome<()> {
// Define the fault - Purpose: One message for every shape problem
        let fault = || error_model_schema("the mapping file does not match the mapping file schema");
// Parse strictly - Purpose: Repeated keys are refused
        let document = strict_json_checking_parse(bytes).map_err(|e| error_model_schema(&format!("the mapping file is not acceptable JSON: {e}")))?;
// Require an object - Purpose: The top level shape
        let object = document.as_object().ok_or_else(fault)?;
// Require the version and no unknown field - Purpose: A misspelled field must not pass silently
        if object.get("schema_version").and_then(|v| v.as_str()) != Some("1") || object.keys().any(|k| !["schema_version", "mappings", "first_party_modules"].contains(&k.as_str())) { return Err(fault()); }
// Loop block: for each mapping, replace the entry - Purpose: The user's word wins
        for (module, names) in object.get("mappings").map(|v| v.as_object().ok_or_else(fault)).transpose()?.into_iter().flatten() {
// Read the distribution names - Purpose: A non empty list of texts
            let names = names.as_array().filter(|list| !list.is_empty()).ok_or_else(fault)?.iter().map(|n| n.as_str().map(pin_sources_normalize).filter(|n| !n.is_empty()).ok_or_else(fault)).collect::<Outcome<Vec<_>>>()?;
// Store the mapping - Purpose: Used by lookup
            self.distributions.insert(module.clone(), names);
        }
// Loop block: for each first party module, remember it - Purpose: It is excluded
        for module in object.get("first_party_modules").map(|v| v.as_array().ok_or_else(fault)).transpose()?.into_iter().flatten() {
// Store the name - Purpose: It must be text
            self.first_party.insert(module.as_str().ok_or_else(fault)?.to_string());
        }
// Report success - Purpose: The table is extended
        Ok(())
    }

// Define a function called mapping_table_is_standard with a module - Purpose: Say whether Python itself provides it
    pub fn mapping_table_is_standard(&self, module: &str) -> bool {
// Check the top level name - Purpose: Submodules belong to it
        self.standard.contains(module.split('.').next().unwrap_or(""))
    }

// Define a function called mapping_table_is_first_party with a module - Purpose: Say whether the user owns it
    pub fn mapping_table_is_first_party(&self, module: &str) -> bool {
// Check every dotted prefix - Purpose: Naming a package covers its submodules
        mapping_table_prefixes(module).any(|prefix| self.first_party.contains(prefix))
    }

// Define a function called mapping_table_lookup with a module - Purpose: Find candidate distributions, longest prefix first
    pub fn mapping_table_lookup(&self, module: &str) -> Option<&[String]> {
// Try each prefix - Purpose: Namespace packages need the longer form
        mapping_table_prefixes(module).find_map(|prefix| self.distributions.get(prefix)).map(Vec::as_slice)
    }
}

// Define a function called mapping_table_prefixes with a module - Purpose: The module and each parent, longest first
fn mapping_table_prefixes(module: &str) -> impl Iterator<Item = &str> {
// Drop one dotted part at a time - Purpose: Until nothing remains
    std::iter::successors(Some(module), |name| name.rsplit_once('.').map(|(parent, _)| parent))
}
