// auto-generated: "lalrpop 0.23.2"
// sha3: 3f30a848d440f837c969914cb25db13cedc4a1ba2e5ac14673b936992fb80eac
// features: 
use crate::tree::{lexer::Token, syntax::*};
#[allow(unused_extern_crates)]
extern crate lalrpop_util as __lalrpop_util;
#[allow(unused_imports)]
use self::__lalrpop_util::state_machine as __state_machine;
#[allow(unused_extern_crates)]
extern crate alloc;

#[rustfmt::skip]
#[allow(explicit_outlives_requirements, non_snake_case, non_camel_case_types, unused_mut, unused_variables, unused_imports, unused_parens, clippy::needless_lifetimes, clippy::type_complexity, clippy::needless_return, clippy::too_many_arguments, clippy::match_single_binding, clippy::clone_on_copy, clippy::unit_arg)]
mod __parse__Line {

    use crate::tree::{lexer::Token, syntax::*};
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
        Variant1(Mark<'i>),
        Variant2(Token<'i>),
        Variant3(Option<&'i str>),
        Variant4(alloc::vec::Vec<Mark<'i>>),
        Variant5(alloc::vec::Vec<&'i str>),
        Variant6(Line<'i>),
    }
    const __ACTION: &[i8] = &[
        // State 0
        2, 0, 0, 0, 0, 0, 13, 0, 0, 0,
        // State 1
        0, 16, 5, 17, 0, 18, 0, 0, 0, 0,
        // State 2
        0, 0, 0, 0, 0, 0, 21, 0, 0, 0,
        // State 3
        0, 23, 6, 24, 0, 18, 0, 0, 0, 0,
        // State 4
        0, 0, 0, 0, 0, 18, 0, 0, 0, 0,
        // State 5
        0, 0, 0, 0, 0, 18, 0, 0, 0, 0,
        // State 6
        0, 0, 31, 0, 0, 18, 0, 0, 9, 0,
        // State 7
        0, 0, 0, 0, 0, 18, 0, 0, 0, 0,
        // State 8
        0, 0, 35, 0, 0, 18, 0, 0, 0, 0,
        // State 9
        0, 0, 0, 0, 0, 18, 0, 0, 0, 0,
        // State 10
        0, 0, 0, 0, 0, 0, 14, 3, 0, 0,
        // State 11
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        // State 12
        0, 0, 0, 0, 0, 0, -15, -15, 0, 19,
        // State 13
        0, 0, 0, 0, 0, 0, -16, -16, 0, 0,
        // State 14
        0, 0, 0, 0, 0, 25, 0, 0, 0, 0,
        // State 15
        0, -5, -5, -5, 0, -5, 0, 0, 0, 0,
        // State 16
        0, 0, 0, 0, 26, 0, 0, 0, 0, 0,
        // State 17
        0, 0, -9, 0, 0, -9, 0, 0, 0, 0,
        // State 18
        0, 0, 0, 0, 0, 0, 7, 0, 0, 0,
        // State 19
        0, 0, 0, 0, 0, 0, 14, 0, 0, 0,
        // State 20
        0, 0, 0, 0, 0, 0, -15, 0, 0, 0,
        // State 21
        0, 0, 0, 0, 0, 25, 0, 0, 0, 0,
        // State 22
        0, -6, -6, -6, 0, -6, 0, 0, 0, 0,
        // State 23
        0, 0, 0, 0, 28, 0, 0, 0, 0, 0,
        // State 24
        0, 0, -10, 0, 0, -10, 0, 0, 0, 0,
        // State 25
        0, 0, 0, 0, 0, 0, 8, 0, 0, 0,
        // State 26
        0, 0, 0, 0, 0, 25, 0, 0, 0, 0,
        // State 27
        0, 0, 0, 0, 0, 0, 10, 0, 0, 0,
        // State 28
        0, 0, 0, 0, 0, 25, 0, 0, 0, 0,
        // State 29
        0, 0, 33, 0, 0, 25, 0, 0, 0, 0,
        // State 30
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        // State 31
        0, 0, 0, 0, 0, 25, 0, 0, 0, 0,
        // State 32
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        // State 33
        0, 0, 37, 0, 0, 25, 0, 0, 0, 0,
        // State 34
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        // State 35
        0, 0, 0, 0, 0, 25, 0, 0, 0, 0,
        // State 36
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ];
    fn __action(state: i8, integer: usize) -> i8 {
        __ACTION[(state as usize) * 10 + integer]
    }
    const __EOF_ACTION: &[i8] = &[
        // State 0
        0,
        // State 1
        -18,
        // State 2
        -37,
        // State 3
        -22,
        // State 4
        -17,
        // State 5
        -21,
        // State 6
        -34,
        // State 7
        -25,
        // State 8
        -30,
        // State 9
        -27,
        // State 10
        0,
        // State 11
        -39,
        // State 12
        0,
        // State 13
        -16,
        // State 14
        -20,
        // State 15
        -5,
        // State 16
        0,
        // State 17
        -9,
        // State 18
        0,
        // State 19
        -38,
        // State 20
        -15,
        // State 21
        -24,
        // State 22
        -6,
        // State 23
        0,
        // State 24
        -10,
        // State 25
        0,
        // State 26
        -19,
        // State 27
        0,
        // State 28
        -23,
        // State 29
        -36,
        // State 30
        -33,
        // State 31
        -26,
        // State 32
        -35,
        // State 33
        -32,
        // State 34
        -29,
        // State 35
        -28,
        // State 36
        -31,
    ];
    fn __goto(state: i8, nt: usize) -> i8 {
        match nt {
            2 => 3,
            4 => match state {
                3 => 21,
                4 => 26,
                5 => 28,
                6 => 29,
                7 => 31,
                8 => 33,
                9 => 35,
                _ => 14,
            },
            7 => match state {
                2 => 19,
                _ => 10,
            },
            8 => 11,
            _ => 0,
        }
    }
    #[allow(clippy::needless_raw_string_hashes)]
    const __TERMINAL: &[&str] = &[
        r###""marker""###,
        r###""mark""###,
        r###""text""###,
        r###""quoted""###,
        r###""as""###,
        r###""stereotype""###,
        r###""word""###,
        r###""direction""###,
        r###""color""###,
        r###""arrow""###,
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
        type Success = Line<'i>;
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
            __action(state, 10 - 1)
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
            Token::Marker(_) if true => Some(0),
            Token::Mark(_) if true => Some(1),
            Token::Text(_) if true => Some(2),
            Token::Quoted(_) if true => Some(3),
            Token::As if true => Some(4),
            Token::Stereotype(_) if true => Some(5),
            Token::Word(_) if true => Some(6),
            Token::Direction if true => Some(7),
            Token::Color(_) if true => Some(8),
            Token::Arrow if true => Some(9),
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
            0 | 2 | 3 | 5 | 6 | 8 => match __token {
                Token::Marker(__tok0) | Token::Text(__tok0) | Token::Quoted(__tok0) | Token::Stereotype(__tok0) | Token::Word(__tok0) | Token::Color(__tok0) if true => __Symbol::Variant0(__tok0),
                _ => unreachable!(),
            },
            1 => match __token {
                Token::Mark(__tok0) if true => __Symbol::Variant1(__tok0),
                _ => unreachable!(),
            },
            4 | 7 | 9 => __Symbol::Variant2(__token),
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
                    states_to_pop: 1,
                    nonterminal_produced: 0,
                }
            }
            1 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 0,
                    nonterminal_produced: 0,
                }
            }
            2 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 0,
                    nonterminal_produced: 1,
                }
            }
            3 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 1,
                    nonterminal_produced: 1,
                }
            }
            4 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 1,
                    nonterminal_produced: 2,
                }
            }
            5 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 2,
                    nonterminal_produced: 2,
                }
            }
            6 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 0,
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
                    states_to_pop: 1,
                    nonterminal_produced: 4,
                }
            }
            9 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 2,
                    nonterminal_produced: 4,
                }
            }
            10 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 1,
                    nonterminal_produced: 5,
                }
            }
            11 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 0,
                    nonterminal_produced: 5,
                }
            }
            12 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 0,
                    nonterminal_produced: 6,
                }
            }
            13 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 1,
                    nonterminal_produced: 6,
                }
            }
            14 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 1,
                    nonterminal_produced: 7,
                }
            }
            15 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 2,
                    nonterminal_produced: 7,
                }
            }
            16 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 2,
                    nonterminal_produced: 8,
                }
            }
            17 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 1,
                    nonterminal_produced: 8,
                }
            }
            18 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 3,
                    nonterminal_produced: 8,
                }
            }
            19 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 2,
                    nonterminal_produced: 8,
                }
            }
            20 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 3,
                    nonterminal_produced: 8,
                }
            }
            21 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 2,
                    nonterminal_produced: 8,
                }
            }
            22 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 4,
                    nonterminal_produced: 8,
                }
            }
            23 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 3,
                    nonterminal_produced: 8,
                }
            }
            24 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 4,
                    nonterminal_produced: 8,
                }
            }
            25 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 5,
                    nonterminal_produced: 8,
                }
            }
            26 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 5,
                    nonterminal_produced: 8,
                }
            }
            27 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 6,
                    nonterminal_produced: 8,
                }
            }
            28 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 5,
                    nonterminal_produced: 8,
                }
            }
            29 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 4,
                    nonterminal_produced: 8,
                }
            }
            30 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 6,
                    nonterminal_produced: 8,
                }
            }
            31 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 5,
                    nonterminal_produced: 8,
                }
            }
            32 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 4,
                    nonterminal_produced: 8,
                }
            }
            33 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 3,
                    nonterminal_produced: 8,
                }
            }
            34 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 5,
                    nonterminal_produced: 8,
                }
            }
            35 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 4,
                    nonterminal_produced: 8,
                }
            }
            36 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 2,
                    nonterminal_produced: 8,
                }
            }
            37 => {
                __state_machine::SimulatedReduce::Reduce {
                    states_to_pop: 3,
                    nonterminal_produced: 8,
                }
            }
            38 => __state_machine::SimulatedReduce::Accept,
            _ => panic!("invalid reduction index {__reduce_index}")
        }
    }
    pub struct LineParser {
        _priv: (),
    }

    impl Default for LineParser { fn default() -> Self { Self::new() } }
    impl LineParser {
        pub fn new() -> LineParser {
            LineParser {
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
        ) -> Result<Line<'i>, __lalrpop_util::ParseError<usize, Token<'i>, String>>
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
    ) -> Option<Result<Line<'i>,__lalrpop_util::ParseError<usize, Token<'i>, String>>>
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
                __reduce19(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            20 => {
                __reduce20(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            21 => {
                __reduce21(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            22 => {
                __reduce22(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            23 => {
                __reduce23(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            24 => {
                __reduce24(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            25 => {
                __reduce25(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            26 => {
                __reduce26(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            27 => {
                __reduce27(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            28 => {
                __reduce28(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            29 => {
                __reduce29(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            30 => {
                __reduce30(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            31 => {
                __reduce31(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            32 => {
                __reduce32(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            33 => {
                __reduce33(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            34 => {
                __reduce34(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            35 => {
                __reduce35(__lookahead_start, __symbols, core::marker::PhantomData::<(&())>)
            }
            36 => {
                // Line = "word"+, "direction" => ActionFn(55);
                assert!(__symbols.len() >= 2);
                let __sym1 = __pop_Variant2(__symbols);
                let __sym0 = __pop_Variant5(__symbols);
                let __start = __sym0.0.clone();
                let __end = __sym1.2.clone();
                let __nt = match super::__action55::<>(__sym0, __sym1) {
                    Ok(v) => v,
                    Err(e) => return Some(Err(e)),
                };
                __symbols.push((__start, __Symbol::Variant6(__nt), __end));
                (2, 8)
            }
            37 => {
                // Line = "word"+, "direction", "word"+ => ActionFn(56);
                assert!(__symbols.len() >= 3);
                let __sym2 = __pop_Variant5(__symbols);
                let __sym1 = __pop_Variant2(__symbols);
                let __sym0 = __pop_Variant5(__symbols);
                let __start = __sym0.0.clone();
                let __end = __sym2.2.clone();
                let __nt = match super::__action56::<>(__sym0, __sym1, __sym2) {
                    Ok(v) => v,
                    Err(e) => return Some(Err(e)),
                };
                __symbols.push((__start, __Symbol::Variant6(__nt), __end));
                (3, 8)
            }
            38 => {
                // __Line = Line => ActionFn(0);
                let __sym0 = __pop_Variant6(__symbols);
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
    fn __pop_Variant6<
      'i,
    >(
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>
    ) -> (usize, Line<'i>, usize)
     {
        match __symbols.pop() {
            Some((__l, __Symbol::Variant6(__v), __r)) => (__l, __v, __r),
            _ => __symbol_type_mismatch()
        }
    }
    fn __pop_Variant1<
      'i,
    >(
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>
    ) -> (usize, Mark<'i>, usize)
     {
        match __symbols.pop() {
            Some((__l, __Symbol::Variant1(__v), __r)) => (__l, __v, __r),
            _ => __symbol_type_mismatch()
        }
    }
    fn __pop_Variant3<
      'i,
    >(
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>
    ) -> (usize, Option<&'i str>, usize)
     {
        match __symbols.pop() {
            Some((__l, __Symbol::Variant3(__v), __r)) => (__l, __v, __r),
            _ => __symbol_type_mismatch()
        }
    }
    fn __pop_Variant2<
      'i,
    >(
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>
    ) -> (usize, Token<'i>, usize)
     {
        match __symbols.pop() {
            Some((__l, __Symbol::Variant2(__v), __r)) => (__l, __v, __r),
            _ => __symbol_type_mismatch()
        }
    }
    fn __pop_Variant4<
      'i,
    >(
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>
    ) -> (usize, alloc::vec::Vec<Mark<'i>>, usize)
     {
        match __symbols.pop() {
            Some((__l, __Symbol::Variant4(__v), __r)) => (__l, __v, __r),
            _ => __symbol_type_mismatch()
        }
    }
    fn __pop_Variant5<
      'i,
    >(
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>
    ) -> (usize, alloc::vec::Vec<&'i str>, usize)
     {
        match __symbols.pop() {
            Some((__l, __Symbol::Variant5(__v), __r)) => (__l, __v, __r),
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
        // "color"? = "color" => ActionFn(9);
        let __sym0 = __pop_Variant0(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym0.2.clone();
        let __nt = super::__action9::<>(__sym0);
        __symbols.push((__start, __Symbol::Variant3(__nt), __end));
        (1, 0)
    }
    fn __reduce1<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // "color"? =  => ActionFn(10);
        let __start = __lookahead_start.cloned().or_else(|| __symbols.last().map(|s| s.2.clone())).unwrap_or_default();
        let __end = __start.clone();
        let __nt = super::__action10::<>(&__start, &__end);
        __symbols.push((__start, __Symbol::Variant3(__nt), __end));
        (0, 0)
    }
    fn __reduce2<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // "mark"* =  => ActionFn(15);
        let __start = __lookahead_start.cloned().or_else(|| __symbols.last().map(|s| s.2.clone())).unwrap_or_default();
        let __end = __start.clone();
        let __nt = super::__action15::<>(&__start, &__end);
        __symbols.push((__start, __Symbol::Variant4(__nt), __end));
        (0, 1)
    }
    fn __reduce3<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // "mark"* = "mark"+ => ActionFn(16);
        let __sym0 = __pop_Variant4(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym0.2.clone();
        let __nt = super::__action16::<>(__sym0);
        __symbols.push((__start, __Symbol::Variant4(__nt), __end));
        (1, 1)
    }
    fn __reduce4<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // "mark"+ = "mark" => ActionFn(17);
        let __sym0 = __pop_Variant1(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym0.2.clone();
        let __nt = super::__action17::<>(__sym0);
        __symbols.push((__start, __Symbol::Variant4(__nt), __end));
        (1, 2)
    }
    fn __reduce5<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // "mark"+ = "mark"+, "mark" => ActionFn(18);
        assert!(__symbols.len() >= 2);
        let __sym1 = __pop_Variant1(__symbols);
        let __sym0 = __pop_Variant4(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym1.2.clone();
        let __nt = super::__action18::<>(__sym0, __sym1);
        __symbols.push((__start, __Symbol::Variant4(__nt), __end));
        (2, 2)
    }
    fn __reduce6<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // "stereotype"* =  => ActionFn(11);
        let __start = __lookahead_start.cloned().or_else(|| __symbols.last().map(|s| s.2.clone())).unwrap_or_default();
        let __end = __start.clone();
        let __nt = super::__action11::<>(&__start, &__end);
        __symbols.push((__start, __Symbol::Variant5(__nt), __end));
        (0, 3)
    }
    fn __reduce7<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // "stereotype"* = "stereotype"+ => ActionFn(12);
        let __sym0 = __pop_Variant5(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym0.2.clone();
        let __nt = super::__action12::<>(__sym0);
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
        // "stereotype"+ = "stereotype" => ActionFn(19);
        let __sym0 = __pop_Variant0(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym0.2.clone();
        let __nt = super::__action19::<>(__sym0);
        __symbols.push((__start, __Symbol::Variant5(__nt), __end));
        (1, 4)
    }
    fn __reduce9<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // "stereotype"+ = "stereotype"+, "stereotype" => ActionFn(20);
        assert!(__symbols.len() >= 2);
        let __sym1 = __pop_Variant0(__symbols);
        let __sym0 = __pop_Variant5(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym1.2.clone();
        let __nt = super::__action20::<>(__sym0, __sym1);
        __symbols.push((__start, __Symbol::Variant5(__nt), __end));
        (2, 4)
    }
    fn __reduce10<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // "text"? = "text" => ActionFn(13);
        let __sym0 = __pop_Variant0(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym0.2.clone();
        let __nt = super::__action13::<>(__sym0);
        __symbols.push((__start, __Symbol::Variant3(__nt), __end));
        (1, 5)
    }
    fn __reduce11<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // "text"? =  => ActionFn(14);
        let __start = __lookahead_start.cloned().or_else(|| __symbols.last().map(|s| s.2.clone())).unwrap_or_default();
        let __end = __start.clone();
        let __nt = super::__action14::<>(&__start, &__end);
        __symbols.push((__start, __Symbol::Variant3(__nt), __end));
        (0, 5)
    }
    fn __reduce12<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // "word"* =  => ActionFn(5);
        let __start = __lookahead_start.cloned().or_else(|| __symbols.last().map(|s| s.2.clone())).unwrap_or_default();
        let __end = __start.clone();
        let __nt = super::__action5::<>(&__start, &__end);
        __symbols.push((__start, __Symbol::Variant5(__nt), __end));
        (0, 6)
    }
    fn __reduce13<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // "word"* = "word"+ => ActionFn(6);
        let __sym0 = __pop_Variant5(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym0.2.clone();
        let __nt = super::__action6::<>(__sym0);
        __symbols.push((__start, __Symbol::Variant5(__nt), __end));
        (1, 6)
    }
    fn __reduce14<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // "word"+ = "word" => ActionFn(7);
        let __sym0 = __pop_Variant0(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym0.2.clone();
        let __nt = super::__action7::<>(__sym0);
        __symbols.push((__start, __Symbol::Variant5(__nt), __end));
        (1, 7)
    }
    fn __reduce15<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // "word"+ = "word"+, "word" => ActionFn(8);
        assert!(__symbols.len() >= 2);
        let __sym1 = __pop_Variant0(__symbols);
        let __sym0 = __pop_Variant5(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym1.2.clone();
        let __nt = super::__action8::<>(__sym0, __sym1);
        __symbols.push((__start, __Symbol::Variant5(__nt), __end));
        (2, 7)
    }
    fn __reduce16<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Line = "marker", "text" => ActionFn(39);
        assert!(__symbols.len() >= 2);
        let __sym1 = __pop_Variant0(__symbols);
        let __sym0 = __pop_Variant0(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym1.2.clone();
        let __nt = super::__action39::<>(__sym0, __sym1);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (2, 8)
    }
    fn __reduce17<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Line = "marker" => ActionFn(40);
        let __sym0 = __pop_Variant0(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym0.2.clone();
        let __nt = super::__action40::<>(__sym0);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (1, 8)
    }
    fn __reduce18<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Line = "marker", "text", "stereotype"+ => ActionFn(41);
        assert!(__symbols.len() >= 3);
        let __sym2 = __pop_Variant5(__symbols);
        let __sym1 = __pop_Variant0(__symbols);
        let __sym0 = __pop_Variant0(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym2.2.clone();
        let __nt = super::__action41::<>(__sym0, __sym1, __sym2);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (3, 8)
    }
    fn __reduce19<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Line = "marker", "stereotype"+ => ActionFn(42);
        assert!(__symbols.len() >= 2);
        let __sym1 = __pop_Variant5(__symbols);
        let __sym0 = __pop_Variant0(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym1.2.clone();
        let __nt = super::__action42::<>(__sym0, __sym1);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (2, 8)
    }
    fn __reduce20<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Line = "marker", "mark"+, "text" => ActionFn(43);
        assert!(__symbols.len() >= 3);
        let __sym2 = __pop_Variant0(__symbols);
        let __sym1 = __pop_Variant4(__symbols);
        let __sym0 = __pop_Variant0(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym2.2.clone();
        let __nt = super::__action43::<>(__sym0, __sym1, __sym2);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (3, 8)
    }
    fn __reduce21<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Line = "marker", "mark"+ => ActionFn(44);
        assert!(__symbols.len() >= 2);
        let __sym1 = __pop_Variant4(__symbols);
        let __sym0 = __pop_Variant0(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym1.2.clone();
        let __nt = super::__action44::<>(__sym0, __sym1);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (2, 8)
    }
    fn __reduce22<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Line = "marker", "mark"+, "text", "stereotype"+ => ActionFn(45);
        assert!(__symbols.len() >= 4);
        let __sym3 = __pop_Variant5(__symbols);
        let __sym2 = __pop_Variant0(__symbols);
        let __sym1 = __pop_Variant4(__symbols);
        let __sym0 = __pop_Variant0(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym3.2.clone();
        let __nt = super::__action45::<>(__sym0, __sym1, __sym2, __sym3);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (4, 8)
    }
    fn __reduce23<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Line = "marker", "mark"+, "stereotype"+ => ActionFn(46);
        assert!(__symbols.len() >= 3);
        let __sym2 = __pop_Variant5(__symbols);
        let __sym1 = __pop_Variant4(__symbols);
        let __sym0 = __pop_Variant0(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym2.2.clone();
        let __nt = super::__action46::<>(__sym0, __sym1, __sym2);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (3, 8)
    }
    fn __reduce24<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Line = "marker", "quoted", "as", "word" => ActionFn(31);
        assert!(__symbols.len() >= 4);
        let __sym3 = __pop_Variant0(__symbols);
        let __sym2 = __pop_Variant2(__symbols);
        let __sym1 = __pop_Variant0(__symbols);
        let __sym0 = __pop_Variant0(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym3.2.clone();
        let __nt = super::__action31::<>(__sym0, __sym1, __sym2, __sym3);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (4, 8)
    }
    fn __reduce25<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Line = "marker", "quoted", "as", "word", "stereotype"+ => ActionFn(32);
        assert!(__symbols.len() >= 5);
        let __sym4 = __pop_Variant5(__symbols);
        let __sym3 = __pop_Variant0(__symbols);
        let __sym2 = __pop_Variant2(__symbols);
        let __sym1 = __pop_Variant0(__symbols);
        let __sym0 = __pop_Variant0(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym4.2.clone();
        let __nt = super::__action32::<>(__sym0, __sym1, __sym2, __sym3, __sym4);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (5, 8)
    }
    fn __reduce26<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Line = "marker", "mark"+, "quoted", "as", "word" => ActionFn(33);
        assert!(__symbols.len() >= 5);
        let __sym4 = __pop_Variant0(__symbols);
        let __sym3 = __pop_Variant2(__symbols);
        let __sym2 = __pop_Variant0(__symbols);
        let __sym1 = __pop_Variant4(__symbols);
        let __sym0 = __pop_Variant0(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym4.2.clone();
        let __nt = super::__action33::<>(__sym0, __sym1, __sym2, __sym3, __sym4);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (5, 8)
    }
    fn __reduce27<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Line = "marker", "mark"+, "quoted", "as", "word", "stereotype"+ => ActionFn(34);
        assert!(__symbols.len() >= 6);
        let __sym5 = __pop_Variant5(__symbols);
        let __sym4 = __pop_Variant0(__symbols);
        let __sym3 = __pop_Variant2(__symbols);
        let __sym2 = __pop_Variant0(__symbols);
        let __sym1 = __pop_Variant4(__symbols);
        let __sym0 = __pop_Variant0(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym5.2.clone();
        let __nt = super::__action34::<>(__sym0, __sym1, __sym2, __sym3, __sym4, __sym5);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (6, 8)
    }
    fn __reduce28<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Line = "word", "arrow", "word", "color", "text" => ActionFn(47);
        assert!(__symbols.len() >= 5);
        let __sym4 = __pop_Variant0(__symbols);
        let __sym3 = __pop_Variant0(__symbols);
        let __sym2 = __pop_Variant0(__symbols);
        let __sym1 = __pop_Variant2(__symbols);
        let __sym0 = __pop_Variant0(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym4.2.clone();
        let __nt = super::__action47::<>(__sym0, __sym1, __sym2, __sym3, __sym4);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (5, 8)
    }
    fn __reduce29<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Line = "word", "arrow", "word", "color" => ActionFn(48);
        assert!(__symbols.len() >= 4);
        let __sym3 = __pop_Variant0(__symbols);
        let __sym2 = __pop_Variant0(__symbols);
        let __sym1 = __pop_Variant2(__symbols);
        let __sym0 = __pop_Variant0(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym3.2.clone();
        let __nt = super::__action48::<>(__sym0, __sym1, __sym2, __sym3);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (4, 8)
    }
    fn __reduce30<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Line = "word", "arrow", "word", "color", "stereotype"+, "text" => ActionFn(49);
        assert!(__symbols.len() >= 6);
        let __sym5 = __pop_Variant0(__symbols);
        let __sym4 = __pop_Variant5(__symbols);
        let __sym3 = __pop_Variant0(__symbols);
        let __sym2 = __pop_Variant0(__symbols);
        let __sym1 = __pop_Variant2(__symbols);
        let __sym0 = __pop_Variant0(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym5.2.clone();
        let __nt = super::__action49::<>(__sym0, __sym1, __sym2, __sym3, __sym4, __sym5);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (6, 8)
    }
    fn __reduce31<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Line = "word", "arrow", "word", "color", "stereotype"+ => ActionFn(50);
        assert!(__symbols.len() >= 5);
        let __sym4 = __pop_Variant5(__symbols);
        let __sym3 = __pop_Variant0(__symbols);
        let __sym2 = __pop_Variant0(__symbols);
        let __sym1 = __pop_Variant2(__symbols);
        let __sym0 = __pop_Variant0(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym4.2.clone();
        let __nt = super::__action50::<>(__sym0, __sym1, __sym2, __sym3, __sym4);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (5, 8)
    }
    fn __reduce32<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Line = "word", "arrow", "word", "text" => ActionFn(51);
        assert!(__symbols.len() >= 4);
        let __sym3 = __pop_Variant0(__symbols);
        let __sym2 = __pop_Variant0(__symbols);
        let __sym1 = __pop_Variant2(__symbols);
        let __sym0 = __pop_Variant0(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym3.2.clone();
        let __nt = super::__action51::<>(__sym0, __sym1, __sym2, __sym3);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (4, 8)
    }
    fn __reduce33<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Line = "word", "arrow", "word" => ActionFn(52);
        assert!(__symbols.len() >= 3);
        let __sym2 = __pop_Variant0(__symbols);
        let __sym1 = __pop_Variant2(__symbols);
        let __sym0 = __pop_Variant0(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym2.2.clone();
        let __nt = super::__action52::<>(__sym0, __sym1, __sym2);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (3, 8)
    }
    fn __reduce34<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Line = "word", "arrow", "word", "stereotype"+, "text" => ActionFn(53);
        assert!(__symbols.len() >= 5);
        let __sym4 = __pop_Variant0(__symbols);
        let __sym3 = __pop_Variant5(__symbols);
        let __sym2 = __pop_Variant0(__symbols);
        let __sym1 = __pop_Variant2(__symbols);
        let __sym0 = __pop_Variant0(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym4.2.clone();
        let __nt = super::__action53::<>(__sym0, __sym1, __sym2, __sym3, __sym4);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (5, 8)
    }
    fn __reduce35<
        'i,
    >(
        __lookahead_start: Option<&usize>,
        __symbols: &mut alloc::vec::Vec<(usize,__Symbol<'i>,usize)>,
        _: core::marker::PhantomData<(&'i ())>,
    ) -> (usize, usize)
    {
        // Line = "word", "arrow", "word", "stereotype"+ => ActionFn(54);
        assert!(__symbols.len() >= 4);
        let __sym3 = __pop_Variant5(__symbols);
        let __sym2 = __pop_Variant0(__symbols);
        let __sym1 = __pop_Variant2(__symbols);
        let __sym0 = __pop_Variant0(__symbols);
        let __start = __sym0.0.clone();
        let __end = __sym3.2.clone();
        let __nt = super::__action54::<>(__sym0, __sym1, __sym2, __sym3);
        __symbols.push((__start, __Symbol::Variant6(__nt), __end));
        (4, 8)
    }
}
#[allow(unused_imports)]
pub use self::__parse__Line::LineParser;

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action0<
    'i,
>(
    (_, __0, _): (usize, Line<'i>, usize),
) -> Line<'i>
{
    __0
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action1<
    'i,
>(
    (_, marker, _): (usize, &'i str, usize),
    (_, marks, _): (usize, alloc::vec::Vec<Mark<'i>>, usize),
    (_, text, _): (usize, Option<&'i str>, usize),
    (_, stereotypes, _): (usize, alloc::vec::Vec<&'i str>, usize),
) -> Line<'i>
{
    {
        let label = text.map(|text| text.to_owned());
        Line::Node(Node { stereotypes, ..Node::new(marker, &marks, label) })
    }
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action2<
    'i,
>(
    (_, marker, _): (usize, &'i str, usize),
    (_, marks, _): (usize, alloc::vec::Vec<Mark<'i>>, usize),
    (_, text, _): (usize, &'i str, usize),
    (_, _, _): (usize, Token<'i>, usize),
    (_, code, _): (usize, &'i str, usize),
    (_, stereotypes, _): (usize, alloc::vec::Vec<&'i str>, usize),
) -> Line<'i>
{
    Line::Node(Node { stereotypes, code: Some(code), ..Node::new(marker, &marks, Some(text.to_owned())) })
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action3<
    'i,
>(
    (_, from, _): (usize, &'i str, usize),
    (_, _, _): (usize, Token<'i>, usize),
    (_, to, _): (usize, &'i str, usize),
    (_, color, _): (usize, Option<&'i str>, usize),
    (_, stereotypes, _): (usize, alloc::vec::Vec<&'i str>, usize),
    (_, _, _): (usize, Option<&'i str>, usize),
) -> Line<'i>
{
    Line::Link(Link { from, to, color, stereotypes })
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action4<
    'i,
>(
    (_, words, _): (usize, alloc::vec::Vec<&'i str>, usize),
    (_, _, _): (usize, Token<'i>, usize),
    (_, _, _): (usize, alloc::vec::Vec<&'i str>, usize),
) -> Result<Line<'i>,__lalrpop_util::ParseError<usize,Token<'i>,String>>
{
    read_direction(&words).ok_or_else(|| "it names no side".to_owned()).map_err(|error| lalrpop_util::ParseError::User { error })
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action5<
    'i,
>(
    __lookbehind: &usize,
    __lookahead: &usize,
) -> alloc::vec::Vec<&'i str>
{
    alloc::vec![]
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action6<
    'i,
>(
    (_, v, _): (usize, alloc::vec::Vec<&'i str>, usize),
) -> alloc::vec::Vec<&'i str>
{
    v
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action7<
    'i,
>(
    (_, __0, _): (usize, &'i str, usize),
) -> alloc::vec::Vec<&'i str>
{
    alloc::vec![__0]
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action8<
    'i,
>(
    (_, v, _): (usize, alloc::vec::Vec<&'i str>, usize),
    (_, e, _): (usize, &'i str, usize),
) -> alloc::vec::Vec<&'i str>
{
    { let mut v = v; v.push(e); v }
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action9<
    'i,
>(
    (_, __0, _): (usize, &'i str, usize),
) -> Option<&'i str>
{
    Some(__0)
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action10<
    'i,
>(
    __lookbehind: &usize,
    __lookahead: &usize,
) -> Option<&'i str>
{
    None
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action11<
    'i,
>(
    __lookbehind: &usize,
    __lookahead: &usize,
) -> alloc::vec::Vec<&'i str>
{
    alloc::vec![]
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action12<
    'i,
>(
    (_, v, _): (usize, alloc::vec::Vec<&'i str>, usize),
) -> alloc::vec::Vec<&'i str>
{
    v
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action13<
    'i,
>(
    (_, __0, _): (usize, &'i str, usize),
) -> Option<&'i str>
{
    Some(__0)
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action14<
    'i,
>(
    __lookbehind: &usize,
    __lookahead: &usize,
) -> Option<&'i str>
{
    None
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action15<
    'i,
>(
    __lookbehind: &usize,
    __lookahead: &usize,
) -> alloc::vec::Vec<Mark<'i>>
{
    alloc::vec![]
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action16<
    'i,
>(
    (_, v, _): (usize, alloc::vec::Vec<Mark<'i>>, usize),
) -> alloc::vec::Vec<Mark<'i>>
{
    v
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action17<
    'i,
>(
    (_, __0, _): (usize, Mark<'i>, usize),
) -> alloc::vec::Vec<Mark<'i>>
{
    alloc::vec![__0]
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action18<
    'i,
>(
    (_, v, _): (usize, alloc::vec::Vec<Mark<'i>>, usize),
    (_, e, _): (usize, Mark<'i>, usize),
) -> alloc::vec::Vec<Mark<'i>>
{
    { let mut v = v; v.push(e); v }
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action19<
    'i,
>(
    (_, __0, _): (usize, &'i str, usize),
) -> alloc::vec::Vec<&'i str>
{
    alloc::vec![__0]
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes, clippy::just_underscores_and_digits, clippy::extra_unused_type_parameters)]
fn __action20<
    'i,
>(
    (_, v, _): (usize, alloc::vec::Vec<&'i str>, usize),
    (_, e, _): (usize, &'i str, usize),
) -> alloc::vec::Vec<&'i str>
{
    { let mut v = v; v.push(e); v }
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action21<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, Token<'i>, usize),
    __2: (usize, &'i str, usize),
    __3: (usize, &'i str, usize),
    __4: (usize, alloc::vec::Vec<&'i str>, usize),
    __5: (usize, Option<&'i str>, usize),
) -> Line<'i>
{
    let __start0 = __3.0.clone();
    let __end0 = __3.2.clone();
    let __temp0 = __action9(
        __3,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action3(
        __0,
        __1,
        __2,
        __temp0,
        __4,
        __5,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action22<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, Token<'i>, usize),
    __2: (usize, &'i str, usize),
    __3: (usize, alloc::vec::Vec<&'i str>, usize),
    __4: (usize, Option<&'i str>, usize),
) -> Line<'i>
{
    let __start0 = __2.2.clone();
    let __end0 = __3.0.clone();
    let __temp0 = __action10(
        &__start0,
        &__end0,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action3(
        __0,
        __1,
        __2,
        __temp0,
        __3,
        __4,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action23<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, Option<&'i str>, usize),
    __2: (usize, alloc::vec::Vec<&'i str>, usize),
) -> Line<'i>
{
    let __start0 = __0.2.clone();
    let __end0 = __1.0.clone();
    let __temp0 = __action15(
        &__start0,
        &__end0,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action1(
        __0,
        __temp0,
        __1,
        __2,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action24<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, alloc::vec::Vec<Mark<'i>>, usize),
    __2: (usize, Option<&'i str>, usize),
    __3: (usize, alloc::vec::Vec<&'i str>, usize),
) -> Line<'i>
{
    let __start0 = __1.0.clone();
    let __end0 = __1.2.clone();
    let __temp0 = __action16(
        __1,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action1(
        __0,
        __temp0,
        __2,
        __3,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action25<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, &'i str, usize),
    __2: (usize, Token<'i>, usize),
    __3: (usize, &'i str, usize),
    __4: (usize, alloc::vec::Vec<&'i str>, usize),
) -> Line<'i>
{
    let __start0 = __0.2.clone();
    let __end0 = __1.0.clone();
    let __temp0 = __action15(
        &__start0,
        &__end0,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action2(
        __0,
        __temp0,
        __1,
        __2,
        __3,
        __4,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action26<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, alloc::vec::Vec<Mark<'i>>, usize),
    __2: (usize, &'i str, usize),
    __3: (usize, Token<'i>, usize),
    __4: (usize, &'i str, usize),
    __5: (usize, alloc::vec::Vec<&'i str>, usize),
) -> Line<'i>
{
    let __start0 = __1.0.clone();
    let __end0 = __1.2.clone();
    let __temp0 = __action16(
        __1,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action2(
        __0,
        __temp0,
        __2,
        __3,
        __4,
        __5,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action27<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, Option<&'i str>, usize),
) -> Line<'i>
{
    let __start0 = __1.2.clone();
    let __end0 = __1.2.clone();
    let __temp0 = __action11(
        &__start0,
        &__end0,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action23(
        __0,
        __1,
        __temp0,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action28<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, Option<&'i str>, usize),
    __2: (usize, alloc::vec::Vec<&'i str>, usize),
) -> Line<'i>
{
    let __start0 = __2.0.clone();
    let __end0 = __2.2.clone();
    let __temp0 = __action12(
        __2,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action23(
        __0,
        __1,
        __temp0,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action29<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, alloc::vec::Vec<Mark<'i>>, usize),
    __2: (usize, Option<&'i str>, usize),
) -> Line<'i>
{
    let __start0 = __2.2.clone();
    let __end0 = __2.2.clone();
    let __temp0 = __action11(
        &__start0,
        &__end0,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action24(
        __0,
        __1,
        __2,
        __temp0,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action30<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, alloc::vec::Vec<Mark<'i>>, usize),
    __2: (usize, Option<&'i str>, usize),
    __3: (usize, alloc::vec::Vec<&'i str>, usize),
) -> Line<'i>
{
    let __start0 = __3.0.clone();
    let __end0 = __3.2.clone();
    let __temp0 = __action12(
        __3,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action24(
        __0,
        __1,
        __2,
        __temp0,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action31<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, &'i str, usize),
    __2: (usize, Token<'i>, usize),
    __3: (usize, &'i str, usize),
) -> Line<'i>
{
    let __start0 = __3.2.clone();
    let __end0 = __3.2.clone();
    let __temp0 = __action11(
        &__start0,
        &__end0,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action25(
        __0,
        __1,
        __2,
        __3,
        __temp0,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action32<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, &'i str, usize),
    __2: (usize, Token<'i>, usize),
    __3: (usize, &'i str, usize),
    __4: (usize, alloc::vec::Vec<&'i str>, usize),
) -> Line<'i>
{
    let __start0 = __4.0.clone();
    let __end0 = __4.2.clone();
    let __temp0 = __action12(
        __4,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action25(
        __0,
        __1,
        __2,
        __3,
        __temp0,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action33<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, alloc::vec::Vec<Mark<'i>>, usize),
    __2: (usize, &'i str, usize),
    __3: (usize, Token<'i>, usize),
    __4: (usize, &'i str, usize),
) -> Line<'i>
{
    let __start0 = __4.2.clone();
    let __end0 = __4.2.clone();
    let __temp0 = __action11(
        &__start0,
        &__end0,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action26(
        __0,
        __1,
        __2,
        __3,
        __4,
        __temp0,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action34<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, alloc::vec::Vec<Mark<'i>>, usize),
    __2: (usize, &'i str, usize),
    __3: (usize, Token<'i>, usize),
    __4: (usize, &'i str, usize),
    __5: (usize, alloc::vec::Vec<&'i str>, usize),
) -> Line<'i>
{
    let __start0 = __5.0.clone();
    let __end0 = __5.2.clone();
    let __temp0 = __action12(
        __5,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action26(
        __0,
        __1,
        __2,
        __3,
        __4,
        __temp0,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action35<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, Token<'i>, usize),
    __2: (usize, &'i str, usize),
    __3: (usize, &'i str, usize),
    __4: (usize, Option<&'i str>, usize),
) -> Line<'i>
{
    let __start0 = __3.2.clone();
    let __end0 = __4.0.clone();
    let __temp0 = __action11(
        &__start0,
        &__end0,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action21(
        __0,
        __1,
        __2,
        __3,
        __temp0,
        __4,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action36<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, Token<'i>, usize),
    __2: (usize, &'i str, usize),
    __3: (usize, &'i str, usize),
    __4: (usize, alloc::vec::Vec<&'i str>, usize),
    __5: (usize, Option<&'i str>, usize),
) -> Line<'i>
{
    let __start0 = __4.0.clone();
    let __end0 = __4.2.clone();
    let __temp0 = __action12(
        __4,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action21(
        __0,
        __1,
        __2,
        __3,
        __temp0,
        __5,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action37<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, Token<'i>, usize),
    __2: (usize, &'i str, usize),
    __3: (usize, Option<&'i str>, usize),
) -> Line<'i>
{
    let __start0 = __2.2.clone();
    let __end0 = __3.0.clone();
    let __temp0 = __action11(
        &__start0,
        &__end0,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action22(
        __0,
        __1,
        __2,
        __temp0,
        __3,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action38<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, Token<'i>, usize),
    __2: (usize, &'i str, usize),
    __3: (usize, alloc::vec::Vec<&'i str>, usize),
    __4: (usize, Option<&'i str>, usize),
) -> Line<'i>
{
    let __start0 = __3.0.clone();
    let __end0 = __3.2.clone();
    let __temp0 = __action12(
        __3,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action22(
        __0,
        __1,
        __2,
        __temp0,
        __4,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action39<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, &'i str, usize),
) -> Line<'i>
{
    let __start0 = __1.0.clone();
    let __end0 = __1.2.clone();
    let __temp0 = __action13(
        __1,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action27(
        __0,
        __temp0,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action40<
    'i,
>(
    __0: (usize, &'i str, usize),
) -> Line<'i>
{
    let __start0 = __0.2.clone();
    let __end0 = __0.2.clone();
    let __temp0 = __action14(
        &__start0,
        &__end0,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action27(
        __0,
        __temp0,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action41<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, &'i str, usize),
    __2: (usize, alloc::vec::Vec<&'i str>, usize),
) -> Line<'i>
{
    let __start0 = __1.0.clone();
    let __end0 = __1.2.clone();
    let __temp0 = __action13(
        __1,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action28(
        __0,
        __temp0,
        __2,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action42<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, alloc::vec::Vec<&'i str>, usize),
) -> Line<'i>
{
    let __start0 = __0.2.clone();
    let __end0 = __1.0.clone();
    let __temp0 = __action14(
        &__start0,
        &__end0,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action28(
        __0,
        __temp0,
        __1,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action43<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, alloc::vec::Vec<Mark<'i>>, usize),
    __2: (usize, &'i str, usize),
) -> Line<'i>
{
    let __start0 = __2.0.clone();
    let __end0 = __2.2.clone();
    let __temp0 = __action13(
        __2,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action29(
        __0,
        __1,
        __temp0,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action44<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, alloc::vec::Vec<Mark<'i>>, usize),
) -> Line<'i>
{
    let __start0 = __1.2.clone();
    let __end0 = __1.2.clone();
    let __temp0 = __action14(
        &__start0,
        &__end0,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action29(
        __0,
        __1,
        __temp0,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action45<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, alloc::vec::Vec<Mark<'i>>, usize),
    __2: (usize, &'i str, usize),
    __3: (usize, alloc::vec::Vec<&'i str>, usize),
) -> Line<'i>
{
    let __start0 = __2.0.clone();
    let __end0 = __2.2.clone();
    let __temp0 = __action13(
        __2,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action30(
        __0,
        __1,
        __temp0,
        __3,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action46<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, alloc::vec::Vec<Mark<'i>>, usize),
    __2: (usize, alloc::vec::Vec<&'i str>, usize),
) -> Line<'i>
{
    let __start0 = __1.2.clone();
    let __end0 = __2.0.clone();
    let __temp0 = __action14(
        &__start0,
        &__end0,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action30(
        __0,
        __1,
        __temp0,
        __2,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action47<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, Token<'i>, usize),
    __2: (usize, &'i str, usize),
    __3: (usize, &'i str, usize),
    __4: (usize, &'i str, usize),
) -> Line<'i>
{
    let __start0 = __4.0.clone();
    let __end0 = __4.2.clone();
    let __temp0 = __action13(
        __4,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action35(
        __0,
        __1,
        __2,
        __3,
        __temp0,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action48<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, Token<'i>, usize),
    __2: (usize, &'i str, usize),
    __3: (usize, &'i str, usize),
) -> Line<'i>
{
    let __start0 = __3.2.clone();
    let __end0 = __3.2.clone();
    let __temp0 = __action14(
        &__start0,
        &__end0,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action35(
        __0,
        __1,
        __2,
        __3,
        __temp0,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action49<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, Token<'i>, usize),
    __2: (usize, &'i str, usize),
    __3: (usize, &'i str, usize),
    __4: (usize, alloc::vec::Vec<&'i str>, usize),
    __5: (usize, &'i str, usize),
) -> Line<'i>
{
    let __start0 = __5.0.clone();
    let __end0 = __5.2.clone();
    let __temp0 = __action13(
        __5,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action36(
        __0,
        __1,
        __2,
        __3,
        __4,
        __temp0,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action50<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, Token<'i>, usize),
    __2: (usize, &'i str, usize),
    __3: (usize, &'i str, usize),
    __4: (usize, alloc::vec::Vec<&'i str>, usize),
) -> Line<'i>
{
    let __start0 = __4.2.clone();
    let __end0 = __4.2.clone();
    let __temp0 = __action14(
        &__start0,
        &__end0,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action36(
        __0,
        __1,
        __2,
        __3,
        __4,
        __temp0,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action51<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, Token<'i>, usize),
    __2: (usize, &'i str, usize),
    __3: (usize, &'i str, usize),
) -> Line<'i>
{
    let __start0 = __3.0.clone();
    let __end0 = __3.2.clone();
    let __temp0 = __action13(
        __3,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action37(
        __0,
        __1,
        __2,
        __temp0,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action52<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, Token<'i>, usize),
    __2: (usize, &'i str, usize),
) -> Line<'i>
{
    let __start0 = __2.2.clone();
    let __end0 = __2.2.clone();
    let __temp0 = __action14(
        &__start0,
        &__end0,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action37(
        __0,
        __1,
        __2,
        __temp0,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action53<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, Token<'i>, usize),
    __2: (usize, &'i str, usize),
    __3: (usize, alloc::vec::Vec<&'i str>, usize),
    __4: (usize, &'i str, usize),
) -> Line<'i>
{
    let __start0 = __4.0.clone();
    let __end0 = __4.2.clone();
    let __temp0 = __action13(
        __4,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action38(
        __0,
        __1,
        __2,
        __3,
        __temp0,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action54<
    'i,
>(
    __0: (usize, &'i str, usize),
    __1: (usize, Token<'i>, usize),
    __2: (usize, &'i str, usize),
    __3: (usize, alloc::vec::Vec<&'i str>, usize),
) -> Line<'i>
{
    let __start0 = __3.2.clone();
    let __end0 = __3.2.clone();
    let __temp0 = __action14(
        &__start0,
        &__end0,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action38(
        __0,
        __1,
        __2,
        __3,
        __temp0,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action55<
    'i,
>(
    __0: (usize, alloc::vec::Vec<&'i str>, usize),
    __1: (usize, Token<'i>, usize),
) -> Result<Line<'i>,__lalrpop_util::ParseError<usize,Token<'i>,String>>
{
    let __start0 = __1.2.clone();
    let __end0 = __1.2.clone();
    let __temp0 = __action5(
        &__start0,
        &__end0,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action4(
        __0,
        __1,
        __temp0,
    )
}

#[allow(clippy::too_many_arguments, clippy::needless_lifetimes,
    clippy::just_underscores_and_digits, clippy::clone_on_copy, clippy::unit_arg)]
fn __action56<
    'i,
>(
    __0: (usize, alloc::vec::Vec<&'i str>, usize),
    __1: (usize, Token<'i>, usize),
    __2: (usize, alloc::vec::Vec<&'i str>, usize),
) -> Result<Line<'i>,__lalrpop_util::ParseError<usize,Token<'i>,String>>
{
    let __start0 = __2.0.clone();
    let __end0 = __2.2.clone();
    let __temp0 = __action6(
        __2,
    );
    let __temp0 = (__start0, __temp0, __end0);
    __action4(
        __0,
        __1,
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
