// auto-generated: "lalrpop 0.23.2"
// sha3: 3edbbda0b19ab78baa8500b86ad617709eacf0db6aac5becd55fa441d826db7e
// features: 
use crate::{parser::regex::{Opening, Token}, railroad::tile::{Count, Frame, Tile}};
#[allow(unused_extern_crates)]
extern crate lalrpop_util as __lalrpop_util;
#[allow(unused_imports)]
use self::__lalrpop_util::state_machine as __state_machine;
#[allow(unused_extern_crates)]
extern crate alloc;

#[rustfmt::skip]
#[allow(explicit_outlives_requirements, non_snake_case, non_camel_case_types, unused_mut, unused_variables, unused_imports, unused_parens, clippy::needless_lifetimes, clippy::type_complexity, clippy::needless_return, clippy::too_many_arguments, clippy::match_single_binding, clippy::clone_on_copy, clippy::unit_arg)]
mod __parse__Choice {

    use crate::{parser::regex::{Opening, Token}, railroad::tile::{Count, Frame, Tile}};
    #[allow(unused_extern_crates)]
    extern crate lalrpop_util as __lalrpop_util;
    #[allow(unused_imports)]
    use self::__lalrpop_util::state_machine as __state_machine;
    #[allow(unused_extern_crates)]
    extern crate alloc;
    use super::__ToTriple;
    #[allow(dead_code)]
    pub(crate) enum __Symbol<'i>
     {
        Variant0(&'i str),
        Variant1(Vec<String>),
        Variant2(Opening<'i>),
        Variant3(Token<'i>),
        Variant4(Count),
        Variant5(Tile),
        Variant6(alloc::vec::Vec<Tile>),
    }
    const __ACTION: &[i8] = &[
        // State 0
        12, 10, 11, 4, 0, -18, 0,
        // State 1
        12, 10, 11, 4, -19, -19, 0,
        // State 2
        0, 0, 0, 0, -10, 5, 0,
        // State 3
        12, 10, 11, 4, -18, -18, 0,
        // State 4
        12, 10, 11, 4, -18, -18, 0,
        // State 5
        12, 10, 11, 4, -18, -18, 0,
        // State 6
        -12, -12, -12, -12, -12, -12, -12,
        // State 7
        0, 0, 0, 0, 0, 0, 0,
        // State 8
        -16, -16, -16, -16, -16, -16, 13,
        // State 9
        -7, -7, -7, -7, -7, -7, -7,
        // State 10
        -8, -8, -8, -8, -8, -8, -8,
        // State 11
        -6, -6, -6, -6, -6, -6, -6,
        // State 12
        -13, -13, -13, -13, -13, -13, -13,
        // State 13
        -17, -17, -17, -17, -17, -17, 13,
        // State 14
        0, 0, 0, 0, -11, 6, 0,
        // State 15
        0, 0, 0, 0, 18, 0, 0,
        // State 16
        0, 0, 0, 0, -4, -4, 0,
        // State 17
        -9, -9, -9, -9, -9, -9, -9,
        // State 18
        0, 0, 0, 0, -5, -5, 0,
    ];
    fn __action(state: i8, integer: usize) -> i8 {
        __ACTION[(state as usize) * 7 + integer]
    }
    const __EOF_ACTION: &[i8] = &[
        // State 0
        -18,
        // State 1
        -19,
        // State 2
        -10,
        // State 3
        0,
        // State 4
        -18,
        // State 5
        -18,
        // State 6
        -12,
        // State 7
        -20,
        // State 8
        -16,
        // State 9
        -7,
        // State 10
        -8,
        // State 11
        -6,
        // State 12
        -13,
        // State 13
        -17,
        // State 14
        -11,
        // State 15
        0,
        // State 16
        -4,
        // State 17
        -9,
        // State 18
        -5,
    ];
    fn __goto(state: i8, nt: usize) -> i8 {
        match nt {
            2 => 14,
            3 => 6,
            4 => match state {
                3 => 15,
                _ => 7,
            },
            5 => match state {
                1 => 13,
                _ => 8,
            },
            7 => 1,
            8 => match state {
                4 => 16,
                5 => 18,
                _ => 2,
            },
            _ => 0,
        }
    }
    #[allow(clippy::needless_raw_string_hashes)]
    const __TERMINAL: &[&str] = &[
        r###""literal""###,
        r###""class""###,
        r###""group""###,
        r###""(""###,
        r###"")""###,
        r###""|""###,
        r###""count""###,
    ];
    fn __expected_tokens(__state: i8) -> alloc::vec::Vec<alloc::string::String> {
        __TERMINAL.iter().enumerate().filter_map(|(index, terminal)| {
            let next_state = __action(__state, index);
            if next_state == 0 {
                None
            } else {
                Some(alloc::string::ToString::to_string(terminal))
            }
        }).collect()
    }
    fn __expected_tokens_from_states<
        'i,
    >(
        __states: &[i8],
        _: core::marker::PhantomData<(&'i ())>,
    ) -> alloc::vec::Vec<alloc::string::String>
    {
        __TERMINAL.iter().enumerate().filter_map(|(index, terminal)| {
            if __accepts(None, __states, Some(index), core::marker::PhantomData::<(&())>) {
                Some(alloc::string::ToString::to_string(terminal))
            } else {
                None
            }
        }).collect()
    }
    struct __StateMachine<'i>
    where 
    {
        __phantom: core::marker::PhantomData<(&'i ())>,
    }
    impl<'i> __state_machine::ParserDefinition for __StateMachine<'i>
    where 
    {
        type Location = usize;
        type Error = String;
        type Token = Token<'i>;
        type TokenIndex = usize;
        type Symbol = __Symbol<'i>;
        type Success = Tile;
        type StateIndex = i8;
        type Action = i8;
        type ReduceIndex = i8;
        type NonterminalIndex = usize;

        #[inline]
        fn start_location(&self) -> Self::Location {
              Default::default()
        }

        #[inline]
        fn start_state(&self) -> Self::StateIndex {
              0
        }

        #[inline]
        fn token_to_index(&self, token: &Self::Token) -> Option<usize> {
            __token_to_integer(token, core::marker::PhantomData::<(&())>)
        }

        #[inline]
        fn action(&self, state: i8, integer: usize) -> i8 {
            __action(state, integer)
        }

        #[inline]
        fn error_action(&self, state: i8) -> i8 {
            __action(state, 7 - 1)
        }

        #[inline]
        fn eof_action(&self, state: i8) -> i8 {
            __EOF_ACTION[state as usize]
        }

        #[inline]
        fn goto(&self, state: i8, nt: usize) -> i8 {
            __goto(state, nt)
        }

        fn token_to_symbol(&self, token_index: usize, token: Self::Token) -> Self::Symbol {
            __token_to_symbol(token_index, token, core::marker::PhantomData::<(&())>)
        }

        fn expected_tokens(&self, state: i8) -> alloc::vec::Vec<alloc::string::String> {
            __expected_tokens(state)
        }

        fn expected_tokens_from_states(&self, states: &[i8]) -> alloc::vec::Vec<alloc::string::String> {
            __expected_tokens_from_states(states, core::marker::PhantomData::<(&())>)
        }

        #[inline]
        fn uses_error_recovery(&self) -> bool {
            false
        }

        #[inline]
        fn error_recovery_symbol(
            &self,
            recovery: __state_machine::ErrorRecovery<Self>,
        ) -> Self::Symbol {
            panic!("error recovery not enabled for this grammar")
        }

        fn reduce(
            &mut self,
            action: i8,
            start_location: Option<&Self::Location>,
            states: &mut alloc::vec::Vec<i8>,
            symbols: &mut alloc::vec::Vec<__state_machine::SymbolTriple<Self>>,
        ) -> Option<__state_machine::ParseResult<Self>> {
            __reduce(
                action,
                start_location,
                states,
                symbols,
                core::marker::PhantomData::<(&())>,
            )
        }

        fn simulate_reduce(&self, action: i8) -> __state_machine::SimulatedReduce<Self> {
            __simulate_reduce(action, core::marker::PhantomData::<(&())>)
        }
    }
    fn __token_to_integer<
        'i,
    >(
        __token: &Token<'i>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> Option<usize>
    {
        #[warn(unused_variables)]
        match __token {
            Token::Literal(_) if true => Some(0),
            Token::Class(_) if true => Some(1),
            Token::Group(_) if true => Some(2),
            Token::Open(_) if true => Some(3),
            Token::Close if true => Some(4),
            Token::Pipe if true => Some(5),
            Token::Count(_) if true => Some(6),
            _ => None,
        }
    }
    fn __token_to_symbol<
        'i,
    >(
        __token_index: usize,
        __token: Token<'i>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> __Symbol<'i>
    {
        #[allow(clippy::manual_range_patterns)]match __token_index {
            0 | 1 => match __token {
                Token::Literal(__tok0) | Token::Class(__tok0) if true => __Symbol::Variant0(__tok0),
                _ => unreachable!(),
            },
            2 => match __token {
                Token::Group(__tok0) if true => __Symbol::Variant1(__tok0),
                _ => unreachable!(),
            },
            3 => match __token {
                Token::Open(__tok0) if true => __Symbol::Variant2(__tok0),
                _ => unreachable!(),
            },
            4 | 5 => __Symbol::Variant3(__token),
            6 => match __token {
                Token::Count(__tok0) if true => __Symbol::Variant4(__tok0),
                _ => unreachable!(),
            },
            _ => unreachable!(),
        }
    }
    fn __simulate_reduce<
        'i,
    >(
        __reduce_index: i8,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> __state_machine::SimulatedReduce<__StateMachine<'i>>
    {
        match __reduce_index {
            0 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 2,
                    nonterminal_produced: 0,
                }
            }
            1 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 0,
                    nonterminal_produced: 1,
                }
            }
            2 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 1,
                    nonterminal_produced: 1,
                }
            }
            3 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 2,
                    nonterminal_produced: 2,
                }
            }
            4 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 3,
                    nonterminal_produced: 2,
                }
            }
            5 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 1,
                    nonterminal_produced: 3,
                }
            }
            6 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 1,
                    nonterminal_produced: 3,
                }
            }
            7 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 1,
                    nonterminal_produced: 3,
                }
            }
            8 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 3,
                    nonterminal_produced: 3,
                }
            }
            9 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 1,
                    nonterminal_produced: 4,
                }
            }
            10 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 2,
                    nonterminal_produced: 4,
                }
            }
            11 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 1,
                    nonterminal_produced: 5,
                }
            }
            12 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 2,
                    nonterminal_produced: 5,
                }
            }
            13 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 0,
                    nonterminal_produced: 6,
                }
            }
            14 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 1,
                    nonterminal_produced: 6,
                }
            }
            15 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 1,
                    nonterminal_produced: 7,
                }
            }
            16 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 2,
                    nonterminal_produced: 7,
                }
            }
            17 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 0,
                    nonterminal_produced: 8,
                }
            }
            18 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 1,
                    nonterminal_produced: 8,
                }
            }
            19 => __state_machine::SimulatedReduce::Accept,
            _ => panic!("invalid reduction index {__reduce_index}")
        }
    }
    pub struct ChoiceParser {
        _priv: (),
    }

    impl Default for ChoiceParser { fn default() -> Self { Self::new() } }
    impl ChoiceParser {
        pub fn new() -> ChoiceParser {
            ChoiceParser {
                _priv: (),
            }
        }

        #[allow(dead_code)]
        pub fn parse<
            'i,
            __TOKEN: __ToTriple<'i, >,
            __TOKENS: IntoIterator<Item=__TOKEN>,
        >(
            &self,
            __tokens0: __TOKENS,
        ) -> Result<Tile, __lalrpop_util::ParseError<usize, Token<'i>, String>>
        {
            let __tokens = __tokens0.into_iter();
            let mut __tokens = __tokens.map(|t| __ToTriple::to_triple(t));
            __state_machine::Parser::drive(
                __StateMachine {
                    __phantom: core::marker::PhantomData::<(&())>,
                },
                __tokens,
            )
        }
    }
    fn __accepts<
        'i,
    >(
        __error_state: Option<i8>,
        __states: &[i8],
        __opt_integer: Option<usize>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> bool
    {
        let mut __states = __states.to_vec();
        __states.extend(__error_state);
        loop {
            let mut __states_len = __states.len();
            let __top = __states[__states_len - 1];
            let __action = match __opt_integer {
                None => __EOF_ACTION[__top as usize],
                Some(__integer) => __action(__top, __integer),
            };
            if __action == 0 { return false; }
            if __action > 0 { return true; }
            let (__to_pop, __nt) = match __simulate_reduce(-(__action + 1), core::marker::PhantomData::<(&())>) {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop, nonterminal_produced
                } => (states_to_pop, nonterminal_produced),
                __state_machine::SimulatedReduce::Accept => return true,
            };
            __states_len -= __to_pop;
            __states.truncate(__states_len);
            let __top = __states[__states_len - 1];
            let __next_state = __goto(__top, __nt);
            __states.push(__next_state);
        }
    }
    fn __reduce<
        'i,
    >(
        __action: i8,
        __lookahead_start: Option<&usize>,
        __states: &mut alloc::vec::Vec<i8>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> Option<Result<Tile,__lalrpop_util::ParseError<usize, Token<'i>, String>>>
    {
        let (__pop_states, __nonterminal) = match __action {
            0 => {
                __reduce0(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            1 => {
                __reduce1(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            2 => {
                __reduce2(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            3 => {
                __reduce3(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            4 => {
                __reduce4(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            5 => {
                __reduce5(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            6 => {
                __reduce6(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            7 => {
                __reduce7(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            8 => {
                __reduce8(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            9 => {
                __reduce9(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            10 => {
                __reduce10(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            11 => {
                __reduce11(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            12 => {
                __reduce12(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            13 => {
                __reduce13(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            14 => {
                __reduce14(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            15 => {
                __reduce15(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            16 => {
                __reduce16(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            17 => {
                __reduce17(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            18 => {
                __reduce18(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            19 => {
                // __Choice = Choice => ActionFn(0);
                let __sym0 = __pop_Variant5(__symbols);
                let __start = __sym0.0.clone();
                let __end = __sym0.2.clone();
                let __nt = super::__action0::<>(__sym0);
                return Some(Ok(__nt));
            }
            _ => panic!("invalid action code {__action}")
        };
        let __states_len = __states.len();
        __states.truncate(__states_len - __pop_states);
        let __state = *__states.last().unwrap();
        let __next_state = __goto(__state, __nonterminal);
        __states.push(__next_state);
        None
    }
    #[inline(never)]
    fn __symbol_type_mismatch() -> ! {
        panic!("symbol type mismatch")
    }
    fn __pop_Variant4<
      'i,
    >(
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>
    ) -> (usize, Count, usize)
     {
        match __symbols.pop() {
            Some((__l, __Symbol::Variant4(__v), __r)) => (__l, __v, __r),
            _ => __symbol_type_mismatch()
        }
    }
    fn __pop_Variant2<
      'i,
    >(
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>
    ) -> (usize, Opening<'i>, usize)
     {
        match __symbols.pop() {
            Some((__l, __Symbol::Variant2(__v), __r)) => (__l, __v, __r),
            _ => __symbol_type_mismatch()
        }
    }
    fn __pop_Variant5<
      'i,
    >(
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>
    ) -> (usize, Tile, usize)
     {
        match __symbols.pop() {
            Some((__l, __Symbol::Variant5(__v), __r)) => (__l, __v, __r),
            _ => __symbol_type_mismatch()
        }
    }
    fn __pop_Variant3<
      'i,
    >(
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>
    ) -> (usize, Token<'i>, usize)
     {
        match __symbols.pop() {
            Some((__l, __Symbol::Variant3(__v), __r)) => (__l, __v, __r),
            _ => __symbol_type_mismatch()
        }
    }
    fn __pop_Variant1<
      'i,
    >(
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>
    ) -> (usize, Vec<String>, usize)
     {
        match __symbols.pop() {
            Some((__l, __Symbol::Variant1(__v), __r)) => (__l, __v, __r),
            _ => __symbol_type_mismatch()
        }
    }
    fn __pop_Variant6<
      'i,
    >(
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>
    ) -> (usize, alloc::vec::Vec<Tile>, usize)
     {
        match __symbols.pop() {
            Some((__l, __Symbol::Variant6(__v), __r)) => (__l, __v, __r),
            _ => __symbol_type_mismatch()
        }
    }
    fn __pop_Variant0<
      'i,
    >(
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>
    ) -> (usize, &'i str, usize)
     {
        match __symbols.pop() {
            Some((__l, __Symbol::Variant0(__v), __r)) => (__l, __v, __r),
            _ => __symbol_type_mismatch()
        }
    }
    fn __reduce0<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // ("|" <Sequence>) = "|", Sequence => ActionFn(13);
        assert!(__symbols.len() >= 2);
        let __sym1 = __pop_Variant5(__symbols);
        let __sym0 = __pop_Variant3(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym1.2.clone();
        let __nt = super::__action13::<>(__sym0, __sym1);
        __symbols.push((__start, __Symbol::Variant5(__nt), __end));
        (2, 0)
    }
    fn __reduce1<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // ("|" <Sequence>)* =  => ActionFn(11);
        let __start = __lookahead_start.cloned().or_else(|| __symbols.last().map(|s| s.2.clone())).unwrap_or_default();
        let __end = __start.clone();
        let __nt = super::__action11::<>(&__start, &__end);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (0, 1)
    }
    fn __reduce2<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // ("|" <Sequence>)* = ("|" <Sequence>)+ => ActionFn(12);
        let __sym0 = __pop_Variant6(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym0.2.clone();
        let __nt = super::__action12::<>(__sym0);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (1, 1)
    }
    fn __reduce3<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // ("|" <Sequence>)+ = "|", Sequence => ActionFn(18);
        assert!(__symbols.len() >= 2);
        let __sym1 = __pop_Variant5(__symbols);
        let __sym0 = __pop_Variant3(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym1.2.clone();
        let __nt = super::__action18::<>(__sym0, __sym1);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (2, 2)
    }
    fn __reduce4<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // ("|" <Sequence>)+ = ("|" <Sequence>)+, "|", Sequence => ActionFn(19);
        assert!(__symbols.len() >= 3);
        let __sym2 = __pop_Variant5(__symbols);
        let __sym1 = __pop_Variant3(__symbols);
        let __sym0 = __pop_Variant6(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym2.2.clone();
        let __nt = super::__action19::<>(__sym0, __sym1, __sym2);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (3, 2)
    }
    fn __reduce5<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Atom = "literal" => ActionFn(5);
        let __sym0 = __pop_Variant0(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym0.2.clone();
        let __nt = super::__action5::<>(__sym0);
        __symbols.push((__start, __Symbol::Variant5(__nt), __end));
        (1, 3)
    }
    fn __reduce6<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Atom = "class" => ActionFn(6);
        let __sym0 = __pop_Variant0(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym0.2.clone();
        let __nt = super::__action6::<>(__sym0);
        __symbols.push((__start, __Symbol::Variant5(__nt), __end));
        (1, 3)
    }
    fn __reduce7<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Atom = "group" => ActionFn(7);
        let __sym0 = __pop_Variant1(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym0.2.clone();
        let __nt = super::__action7::<>(__sym0);
        __symbols.push((__start, __Symbol::Variant5(__nt), __end));
        (1, 3)
    }
    fn __reduce8<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Atom = "(", Choice, ")" => ActionFn(8);
        assert!(__symbols.len() >= 3);
        let __sym2 = __pop_Variant3(__symbols);
        let __sym1 = __pop_Variant5(__symbols);
        let __sym0 = __pop_Variant2(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym2.2.clone();
        let __nt = super::__action8::<>(__sym0, __sym1, __sym2);
        __symbols.push((__start, __Symbol::Variant5(__nt), __end));
        (3, 3)
    }
    fn __reduce9<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Choice = Sequence => ActionFn(20);
        let __sym0 = __pop_Variant5(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym0.2.clone();
        let __nt = super::__action20::<>(__sym0);
        __symbols.push((__start, __Symbol::Variant5(__nt), __end));
        (1, 4)
    }
    fn __reduce10<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Choice = Sequence, ("|" <Sequence>)+ => ActionFn(21);
        assert!(__symbols.len() >= 2);
        let __sym1 = __pop_Variant6(__symbols);
        let __sym0 = __pop_Variant5(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym1.2.clone();
        let __nt = super::__action21::<>(__sym0, __sym1);
        __symbols.push((__start, __Symbol::Variant5(__nt), __end));
        (2, 4)
    }
    fn __reduce11<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Counted = Atom => ActionFn(3);
        let __sym0 = __pop_Variant5(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym0.2.clone();
        let __nt = super::__action3::<>(__sym0);
        __symbols.push((__start, __Symbol::Variant5(__nt), __end));
        (1, 5)
    }
    fn __reduce12<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Counted = Counted, "count" => ActionFn(4);
        assert!(__symbols.len() >= 2);
        let __sym1 = __pop_Variant4(__symbols);
        let __sym0 = __pop_Variant5(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym1.2.clone();
        let __nt = super::__action4::<>(__sym0, __sym1);
        __symbols.push((__start, __Symbol::Variant5(__nt), __end));
        (2, 5)
    }
    fn __reduce13<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Counted* =  => ActionFn(9);
        let __start = __lookahead_start.cloned().or_else(|| __symbols.last().map(|s| s.2.clone())).unwrap_or_default();
        let __end = __start.clone();
        let __nt = super::__action9::<>(&__start, &__end);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (0, 6)
    }
    fn __reduce14<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Counted* = Counted+ => ActionFn(10);
        let __sym0 = __pop_Variant6(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym0.2.clone();
        let __nt = super::__action10::<>(__sym0);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (1, 6)
    }
    fn __reduce15<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Counted+ = Counted => ActionFn(16);
        let __sym0 = __pop_Variant5(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym0.2.clone();
        let __nt = super::__action16::<>(__sym0);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (1, 7)
    }
    fn __reduce16<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Counted+ = Counted+, Counted => ActionFn(17);
        assert!(__symbols.len() >= 2);
        let __sym1 = __pop_Variant5(__symbols);
        let __sym0 = __pop_Variant6(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym1.2.clone();
        let __nt = super::__action17::<>(__sym0, __sym1);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (2, 7)
    }
    fn __reduce17<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Sequence =  => ActionFn(22);
        let __start = __lookahead_start.cloned().or_else(|| __symbols.last().map(|s| s.2.clone())).unwrap_or_default();
        let __end = __start.clone();
        let __nt = super::__action22::<>(&__start, &__end);
        __symbols.push((__start, __Symbol::Variant5(__nt), __end));
        (0, 8)
    }
    fn __reduce18<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Sequence = Counted+ => ActionFn(23);
        let __sym0 = __pop_Variant6(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym0.2.clone();
        let __nt = super::__action23::<>(__sym0);
        __symbols.push((__start, __Symbol::Variant5(__nt), __end));
        (1, 8)
    }
}
#[allow(unused_imports)]
pub use self::__parse__Choice::ChoiceParser;

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action0<
    'i,
>(
    (_, __0, _): (usize, Tile, usize),
) -> Tile
{
    __0
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action1<
    'i,
>(
    (_, first, _): (usize, Tile, usize),
    (_, rest, _): (usize, alloc::vec::Vec<Tile>, usize),
) -> Tile
{
    Tile::choose([first].into_iter().chain(rest).collect())
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action2<
    'i,
>(
    (_, tiles, _): (usize, alloc::vec::Vec<Tile>, usize),
) -> Tile
{
    Tile::spell(tiles)
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action3<
    'i,
>(
    (_, __0, _): (usize, Tile, usize),
) -> Tile
{
    __0
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action4<
    'i,
>(
    (_, tile, _): (usize, Tile, usize),
    (_, count, _): (usize, Count, usize),
) -> Tile
{
    tile.repeat(count)
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action5<
    'i,
>(
    (_, text, _): (usize, &'i str, usize),
) -> Tile
{
    Tile::named(Frame::Literal, text)
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action6<
    'i,
>(
    (_, text, _): (usize, &'i str, usize),
) -> Tile
{
    Tile::named(Frame::Name, text)
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action7<
    'i,
>(
    (_, items, _): (usize, Vec<String>, usize),
) -> Tile
{
    match items.split_first() {
        Some((first, rest)) if first == "^" && !rest.is_empty() => Tile::AllBut(rest.to_vec()),
        _ => Tile::Group(items),
    }
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action8<
    'i,
>(
    (_, opening, _): (usize, Opening<'i>, usize),
    (_, tile, _): (usize, Tile, usize),
    (_, _, _): (usize, Token<'i>, usize),
) -> Tile
{
    match opening {
        Opening::Plain => tile,
        Opening::Named(name) => Tile::Named(name.to_owned(), Box::new(tile)),
        Opening::Look(sign) => Tile::Look(sign.to_owned(), Box::new(tile)),
    }
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action9<
    'i,
>(
    __lookbehind: &usize,
    __lookahead: &usize,
) -> alloc::vec::Vec<Tile>
{
    alloc::vec![]
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action10<
    'i,
>(
    (_, v, _): (usize, alloc::vec::Vec<Tile>, usize),
) -> alloc::vec::Vec<Tile>
{
    v
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action11<
    'i,
>(
    __lookbehind: &usize,
    __lookahead: &usize,
) -> alloc::vec::Vec<Tile>
{
    alloc::vec![]
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action12<
    'i,
>(
    (_, v, _): (usize, alloc::vec::Vec<Tile>, usize),
) -> alloc::vec::Vec<Tile>
{
    v
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action13<
    'i,
>(
    (_, _, _): (usize, Token<'i>, usize),
    (_, __0, _): (usize, Tile, usize),
) -> Tile
{
    __0
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action14<
    'i,
>(
    (_, __0, _): (usize, Tile, usize),
) -> alloc::vec::Vec<Tile>
{
    alloc::vec![__0]
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action15<
    'i,
>(
    (_, v, _): (usize, alloc::vec::Vec<Tile>, usize),
    (_, e, _): (usize, Tile, usize),
) -> alloc::vec::Vec<Tile>
{
    { let mut v = v; v.push(e); v }
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action16<
    'i,
>(
    (_, __0, _): (usize, Tile, usize),
) -> alloc::vec::Vec<Tile>
{
    alloc::vec![__0]
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action17<
    'i,
>(
    (_, v, _): (usize, alloc::vec::Vec<Tile>, usize),
    (_, e, _): (usize, Tile, usize),
) -> alloc::vec::Vec<Tile>
{
    { let mut v = v; v.push(e); v }
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action18<
    'i,
>(
    __0: (usize, Token<'i>, usize),
    __1: (usize, Tile, usize),
) -> alloc::vec::Vec<Tile>
{
    let __start0 = __0.0.clone();
    let __end0 = __1.2.clone();
    let __temp0 = __action13(
        __0,
        __1,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action14(
        __temp0,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action19<
    'i,
>(
    __0: (usize, alloc::vec::Vec<Tile>, usize),
    __1: (usize, Token<'i>, usize),
    __2: (usize, Tile, usize),
) -> alloc::vec::Vec<Tile>
{
    let __start0 = __1.0.clone();
    let __end0 = __2.2.clone();
    let __temp0 = __action13(
        __1,
        __2,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action15(
        __0,
        __temp0,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action20<
    'i,
>(
    __0: (usize, Tile, usize),
) -> Tile
{
    let __start0 = __0.2.clone();
    let __end0 = __0.2.clone();
    let __temp0 = __action11(
        &__start0,
        &__end0,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action1(
        __0,
        __temp0,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action21<
    'i,
>(
    __0: (usize, Tile, usize),
    __1: (usize, alloc::vec::Vec<Tile>, usize),
) -> Tile
{
    let __start0 = __1.0.clone();
    let __end0 = __1.2.clone();
    let __temp0 = __action12(
        __1,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action1(
        __0,
        __temp0,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action22<
    'i,
>(
    __lookbehind: &usize,
    __lookahead: &usize,
) -> Tile
{
    let __start0 = __lookbehind.clone();
    let __end0 = __lookahead.clone();
    let __temp0 = __action9(
        &__start0,
        &__end0,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action2(
        __temp0,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action23<
    'i,
>(
    __0: (usize, alloc::vec::Vec<Tile>, usize),
) -> Tile
{
    let __start0 = __0.0.clone();
    let __end0 = __0.2.clone();
    let __temp0 = __action10(
        __0,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action2(
        __temp0,
    )
}

#[allow(clippy::type_complexity, dead_code)]
pub trait __ToTriple<'i, >
{
    fn to_triple(self) -> Result<(usize,Token<'i>,usize), __lalrpop_util::ParseError<usize, Token<'i>, String>>;
}

impl<'i, > __ToTriple<'i, > for (usize, Token<'i>, usize)
{
    fn to_triple(self) -> Result<(usize,Token<'i>,usize), __lalrpop_util::ParseError<usize, Token<'i>, String>> {
        Ok(self)
    }
}
impl<'i, > __ToTriple<'i, > for Result<(usize, Token<'i>, usize), String>
{
    fn to_triple(self) -> Result<(usize,Token<'i>,usize), __lalrpop_util::ParseError<usize, Token<'i>, String>> {
        self.map_err(|error| __lalrpop_util::ParseError::User { error })
    }
}
